use super::{blocking, publisher_request};
use crate::game;
use crate::models::{ModeState, PendingPlaytime, PlaySession};
use crate::state::AppState;
use crate::util::{now_ms, open_path};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use tauri::State;
use uuid::Uuid;

#[tauri::command]
pub fn game_uninstall(state: State<'_, AppState>, mode_id: String) -> Value {
    if state.active_game.lock().unwrap().is_some() {
        return json!({ "ok": false, "error": "Сначала закрой игру" });
    }
    let settings = state.store.lock().unwrap().settings.clone();
    let mut settings = settings;
    settings.install_base = state
        .store
        .lock()
        .unwrap()
        .state
        .get(&mode_id)
        .and_then(|mode_state| mode_state.install_dir.clone());
    if let Err(err) = game::uninstall(&settings, &mode_id) {
        return json!({ "ok": false, "error": err });
    }
    let mut store = state.store.lock().unwrap();
    if let Some(mode_state) = store.state.get_mut(&mode_id) {
        mode_state.installed = false;
        mode_state.version = None;
        mode_state.installed_at = 0;
    }
    let _ = store.save_state();
    json!({ "ok": true })
}

#[tauri::command]
pub async fn game_verify(state: State<'_, AppState>, mode_id: String) -> Result<Value, String> {
    let settings = state.store.lock().unwrap().settings.clone();
    let mut settings = settings;
    settings.install_base = state
        .store
        .lock()
        .unwrap()
        .state
        .get(&mode_id)
        .and_then(|mode_state| mode_state.install_dir.clone());
    blocking(move || game::verify_files(&settings, &mode_id)).await?
}

#[tauri::command]
pub fn game_prepare_repair(state: State<'_, AppState>, mode_id: String) -> Result<Value, String> {
    let settings = state.store.lock().unwrap().settings.clone();
    let mut settings = settings;
    settings.install_base = state
        .store
        .lock()
        .unwrap()
        .state
        .get(&mode_id)
        .and_then(|mode_state| mode_state.install_dir.clone());
    game::prepare_repair(&settings, &mode_id)?;
    Ok(json!({ "ok": true }))
}

async fn push_library_state(
    state: &AppState,
    mode_id: &str,
    library: bool,
    hidden: bool,
) -> Result<(), String> {
    let path = format!("/v1/me/library/{mode_id}");
    if library {
        publisher_request(state, "PUT", path, Some(json!({ "hidden": hidden }))).await?;
    } else {
        publisher_request(state, "DELETE", path, None).await?;
    }
    let mut store = state.store.lock().unwrap();
    if let Some(mode_state) = store.state.get_mut(mode_id) {
        mode_state.library_dirty = false;
    }
    store.save_state()
}

#[tauri::command]
pub fn game_set_library(state: State<'_, AppState>, mode_id: String, library: bool) -> Value {
    let mut store = state.store.lock().unwrap();
    match store.set_mode_library(&mode_id, library) {
        Ok(()) => json!({ "ok": true }),
        Err(err) => json!({ "ok": false, "error": err }),
    }
}

#[tauri::command]
pub fn game_set_hidden(state: State<'_, AppState>, mode_id: String, hidden: bool) -> Value {
    let mut store = state.store.lock().unwrap();
    match store.set_mode_hidden(&mode_id, hidden) {
        Ok(()) => json!({ "ok": true }),
        Err(err) => json!({ "ok": false, "error": err }),
    }
}

#[tauri::command]
pub fn game_skip_update(
    state: State<'_, AppState>,
    mode_id: String,
    version: Option<String>,
) -> Value {
    let mut store = state.store.lock().unwrap();
    let mode_state = store
        .state
        .entry(mode_id)
        .or_insert_with(ModeState::default);
    mode_state.skipped_version = version.filter(|value| !value.trim().is_empty());
    match store.save_state() {
        Ok(()) => json!({ "ok": true }),
        Err(err) => json!({ "ok": false, "error": err }),
    }
}

#[tauri::command]
pub fn game_mark_launched(state: State<'_, AppState>, mode_id: String) -> Value {
    let mut store = state.store.lock().unwrap();
    let mode_state = store.state.entry(mode_id).or_insert_with(Default::default);
    mode_state.last_played_at = now_ms();
    let last_played_at = mode_state.last_played_at;
    match store.save_state() {
        Ok(()) => json!({ "ok": true, "lastPlayedAt": last_played_at }),
        Err(err) => json!({ "ok": false, "error": err }),
    }
}

#[tauri::command]
pub fn game_add_playtime(
    state: State<'_, AppState>,
    mode_id: String,
    seconds: u64,
    started_at: Option<u64>,
    session_id: Option<String>,
    ended_at: Option<u64>,
) -> Value {
    let mut store = state.store.lock().unwrap();
    let user_id = store
        .lavunio
        .user
        .as_ref()
        .map(|user| user.id.clone())
        .unwrap_or_default();
    let ended_at = ended_at.unwrap_or_else(now_ms);
    let started_at =
        started_at.unwrap_or_else(|| ended_at.saturating_sub(seconds.saturating_mul(1000)));

    let (playtime_secs, last_played_at, sessions) = {
        let mode_state = store
            .state
            .entry(mode_id.clone())
            .or_insert_with(ModeState::default);
        mode_state.playtime_secs = mode_state.playtime_secs.saturating_add(seconds);
        mode_state.last_played_at = ended_at;
        if seconds > 0 {
            mode_state.sessions.push(PlaySession {
                started_at,
                ended_at,
                seconds,
            });
            if mode_state.sessions.len() > 20 {
                mode_state.sessions.remove(0);
            }
        }
        (
            mode_state.playtime_secs,
            mode_state.last_played_at,
            mode_state.sessions.clone(),
        )
    };

    if seconds > 0 && !user_id.is_empty() {
        let session_id = session_id
            .filter(|value| !value.trim().is_empty())
            .unwrap_or_else(|| Uuid::new_v4().to_string());
        store.pending_playtime.push(PendingPlaytime {
            user_id,
            mode_id,
            session_id,
            seconds,
            started_at,
            ended_at,
        });
        if store.pending_playtime.len() > 500 {
            store.pending_playtime.remove(0);
        }
        let _ = store.save_pending_playtime();
    }

    let response = json!({
        "ok": true,
        "playtimeSecs": playtime_secs,
        "lastPlayedAt": last_played_at,
        "sessions": sessions,
    });
    match store.save_state() {
        Ok(()) => response,
        Err(err) => json!({ "ok": false, "error": err }),
    }
}

#[tauri::command]
pub async fn playtime_sync(state: State<'_, AppState>) -> Result<Value, String> {
    let user_id = {
        let store = state.store.lock().unwrap();
        store
            .lavunio
            .user
            .as_ref()
            .map(|user| user.id.clone())
            .unwrap_or_default()
    };
    if user_id.is_empty() {
        let pending = state.store.lock().unwrap().pending_playtime.len();
        return Ok(json!({ "ok": true, "synced": 0, "pending": pending }));
    }

    // One-time migration of playtime accumulated before server sync existed.
    {
        let mut store = state.store.lock().unwrap();
        let pending_by_mode: HashMap<String, u64> = store
            .pending_playtime
            .iter()
            .filter(|item| item.user_id == user_id)
            .fold(HashMap::new(), |mut totals, item| {
                *totals.entry(item.mode_id.clone()).or_default() += item.seconds;
                totals
            });
        let mut additions = Vec::new();
        for (mode_id, mode_state) in store.state.iter_mut() {
            if mode_state.playtime_migrated {
                continue;
            }
            let already_queued = pending_by_mode.get(mode_id).copied().unwrap_or(0);
            let mut remaining = mode_state.playtime_secs.saturating_sub(already_queued);
            let ended_at = if mode_state.last_played_at > 0 {
                mode_state.last_played_at
            } else {
                now_ms()
            };
            let mut offset = 0u64;
            while remaining > 0 {
                let chunk = remaining.min(7 * 24 * 60 * 60);
                let chunk_ended = ended_at.saturating_sub(offset.saturating_mul(1000));
                additions.push(PendingPlaytime {
                    user_id: user_id.clone(),
                    mode_id: mode_id.clone(),
                    session_id: Uuid::new_v4().to_string(),
                    seconds: chunk,
                    started_at: chunk_ended.saturating_sub(chunk.saturating_mul(1000)),
                    ended_at: chunk_ended,
                });
                offset = offset.saturating_add(chunk);
                remaining -= chunk;
            }
            mode_state.playtime_migrated = true;
        }
        if !additions.is_empty() {
            store.pending_playtime.extend(additions);
            if store.pending_playtime.len() > 500 {
                let excess = store.pending_playtime.len() - 500;
                store.pending_playtime.drain(0..excess);
            }
            let _ = store.save_pending_playtime();
        }
        let _ = store.save_state();
    }

    let pending = state.store.lock().unwrap().pending_playtime.clone();
    let mut synced = 0;
    for item in &pending {
        if item.user_id != user_id {
            continue;
        }
        let payload = json!({
            "sessionId": item.session_id,
            "modeSlug": item.mode_id,
            "seconds": item.seconds,
            "startedAt": item.started_at,
            "endedAt": item.ended_at,
        });
        match publisher_request(
            state.inner(),
            "POST",
            "/v1/me/playtime".to_string(),
            Some(payload),
        )
        .await
        {
            Ok(_) => {
                let mut store = state.store.lock().unwrap();
                store
                    .pending_playtime
                    .retain(|queued| queued.session_id != item.session_id);
                let _ = store.save_pending_playtime();
                synced += 1;
            }
            Err(err) => {
                crate::logging::error("playtime sync", &err);
                break;
            }
        }
    }

    let pending = state.store.lock().unwrap().pending_playtime.len();
    Ok(json!({ "ok": true, "synced": synced, "pending": pending }))
}

#[tauri::command]
pub async fn library_sync(state: State<'_, AppState>) -> Result<Value, String> {
    let dirty: Vec<(String, bool, bool)> = {
        let store = state.store.lock().unwrap();
        store
            .state
            .iter()
            .filter(|(_, mode_state)| mode_state.library_dirty)
            .map(|(mode_id, mode_state)| {
                (
                    mode_id.clone(),
                    mode_state.library.unwrap_or(false),
                    mode_state.hidden,
                )
            })
            .collect()
    };
    let mut pushed = 0;
    for (mode_id, library, hidden) in &dirty {
        match push_library_state(state.inner(), mode_id, *library, *hidden).await {
            Ok(()) => pushed += 1,
            Err(err) => {
                crate::logging::error("library sync", &err);
                break;
            }
        }
    }

    let server =
        match publisher_request(state.inner(), "GET", "/v1/me/library".to_string(), None).await {
            Ok(server) => server,
            Err(err) => {
                let store = state.store.lock().unwrap();
                return Ok(json!({
                    "ok": true,
                    "synced": false,
                    "pushed": pushed,
                    "error": err,
                    "state": &store.state,
                }));
            }
        };

    let mut server_slugs = HashSet::new();
    let mut store = state.store.lock().unwrap();
    if let Some(items) = server.as_array() {
        for item in items {
            let Some(slug) = item.get("slug").and_then(Value::as_str) else {
                continue;
            };
            let mode_state = store.state.entry(slug.to_string()).or_default();
            mode_state.library = Some(true);
            mode_state.hidden = item.get("hidden").and_then(Value::as_bool).unwrap_or(false);
            mode_state.library_dirty = false;
            let playtime = item
                .get("playtimeSecs")
                .and_then(Value::as_u64)
                .unwrap_or(0);
            if playtime > mode_state.playtime_secs {
                mode_state.playtime_secs = playtime;
            }
            let last_played = item
                .get("lastPlayedAt")
                .and_then(Value::as_str)
                .and_then(|value| chrono::DateTime::parse_from_rfc3339(value).ok())
                .map(|value| value.timestamp_millis().max(0) as u64)
                .unwrap_or(0);
            if last_played > mode_state.last_played_at {
                mode_state.last_played_at = last_played;
            }
            server_slugs.insert(slug.to_string());
        }
    }
    for (slug, mode_state) in store.state.iter_mut() {
        if mode_state.library == Some(true)
            && !mode_state.library_dirty
            && !server_slugs.contains(slug)
        {
            mode_state.library = Some(false);
        }
    }
    store.save_state()?;
    let state_value = serde_json::to_value(&store.state).map_err(|error| error.to_string())?;
    Ok(json!({
        "ok": true,
        "synced": true,
        "pushed": pushed,
        "items": server,
        "state": state_value,
    }))
}

#[tauri::command]
pub fn game_open_mode_folder(state: State<'_, AppState>, mode_id: String) -> Result<(), String> {
    if mode_id.is_empty() || mode_id == ".." || mode_id.contains('/') || mode_id.contains('\\') {
        return Err("Некорректный режим".to_string());
    }
    let (settings, install_dir) = {
        let store = state.store.lock().unwrap();
        (
            store.settings.clone(),
            store
                .state
                .get(&mode_id)
                .and_then(|mode_state| mode_state.install_dir.clone()),
        )
    };
    let base = std::path::Path::new(install_dir.as_deref().unwrap_or(&settings.dir));
    let new_dir = base.join("games").join(&mode_id);
    let old_dir = base.join(&mode_id);
    let dir = if new_dir.exists() {
        new_dir
    } else if old_dir.exists() {
        old_dir
    } else {
        std::fs::create_dir_all(&new_dir)
            .map_err(|e| format!("Не удалось создать папку режима: {e}"))?;
        new_dir
    };
    open_path(&dir)
}
