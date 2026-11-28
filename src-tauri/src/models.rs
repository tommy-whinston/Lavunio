use serde::{Deserialize, Serialize};
use std::collections::HashMap;

fn default_loader() -> String {
    "vanilla".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct LavunioUser {
    pub id: String,
    pub username: String,
    pub display_name: String,
    pub email: Option<String>,
    pub email_verified: bool,
    pub role: String,
    pub avatar_url: Option<String>,
    pub minecraft_uuid: Option<String>,
    pub skin_url: Option<String>,
    pub skin_model: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct LavunioSession {
    pub user: Option<LavunioUser>,
    pub access_token: String,
    pub refresh_token: String,
    pub access_expires_at: u64,
    pub game_access_token: String,
    pub game_client_token: String,
    pub game_expires_at: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct HistoryEntry {
    pub version: String,
    pub title: Option<String>,
    pub tags: Vec<String>,
    pub date: String,
    pub time: Option<String>,
    pub changes: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Author {
    pub id: String,
    pub name: String,
    pub avatar: Option<String>,
    pub verified: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Mode {
    pub id: String,
    pub title: String,
    pub mc_version: String,
    pub version: String,
    pub release_date: Option<String>,
    pub version_id: Option<String>,
    #[serde(default = "default_loader")]
    pub loader: String,
    pub loader_version: Option<String>,
    pub size: Option<String>,
    pub players: Option<String>,
    pub accent: Option<String>,
    pub tags: Vec<String>,
    pub image_url: Option<String>,
    pub image: Option<String>,
    pub screenshots: Vec<String>,
    pub installs: Option<u64>,
    pub rating: Option<f64>,
    pub reviews_count: Option<u64>,
    pub author: Option<Author>,
    pub authors: Vec<Author>,
    pub description: String,
    pub short_description: Option<String>,
    pub status: Option<String>,
    pub changelog: String,
    pub history: Vec<HistoryEntry>,
    pub build: Option<BuildInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogPage {
    pub items: Vec<Mode>,
    pub page: u32,
    pub limit: u32,
    pub total: u32,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct CatalogQuery {
    pub q: String,
    pub tag: String,
    pub mc_version: String,
    pub loader: String,
    pub author: String,
    pub sort: String,
    pub page: u32,
    pub limit: u32,
}

impl Default for Mode {
    fn default() -> Self {
        Self {
            id: String::new(),
            title: String::new(),
            mc_version: String::new(),
            version: String::new(),
            release_date: None,
            version_id: None,
            loader: default_loader(),
            loader_version: None,
            size: None,
            players: None,
            accent: None,
            tags: Vec::new(),
            image_url: None,
            image: None,
            screenshots: Vec::new(),
            installs: None,
            rating: None,
            reviews_count: None,
            author: None,
            authors: Vec::new(),
            description: String::new(),
            short_description: None,
            status: None,
            changelog: String::new(),
            history: Vec::new(),
            build: None,
        }
    }
}

impl Mode {
    pub fn build_files(&self) -> u64 {
        self.build.as_ref().map(|b| b.files).unwrap_or(0)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct BuildInfo {
    pub files: u64,
    pub bytes: u64,
    pub version: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub ram_gb: u32,
    pub dir: String,
    pub install_dirs: Vec<String>,
    #[serde(skip)]
    pub install_base: Option<String>,
    pub java_path: String,
    pub width: u32,
    pub height: u32,
    pub fullscreen: bool,
    pub launcher_width: f32,
    pub launcher_height: f32,
    pub jvm_flags: bool,
    pub minimize_on_launch: bool,
    pub lang: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            ram_gb: 4,
            dir: String::new(),
            install_dirs: Vec::new(),
            install_base: None,
            java_path: String::new(),
            width: 925,
            height: 530,
            fullscreen: false,
            launcher_width: 1200.0,
            launcher_height: 740.0,
            jvm_flags: true,
            minimize_on_launch: true,
            lang: "ru".to_string(),
        }
    }
}

impl Settings {
    pub fn with_default_dir(default_dir: &str) -> Self {
        let mut s = Self::default();
        s.dir = default_dir.to_string();
        s.remember_install_dir();
        s
    }

    pub fn remember_install_dir(&mut self) {
        let dir = self.dir.trim();
        if dir.is_empty() {
            return;
        }
        if !self
            .install_dirs
            .iter()
            .any(|item| item.eq_ignore_ascii_case(dir))
        {
            self.install_dirs.push(dir.to_string());
        }
        if self.install_dirs.len() > 10 {
            self.install_dirs.remove(0);
        }
    }

    pub fn ram_gb(&self) -> u32 {
        self.ram_gb.clamp(1, 64)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct GameAccount {
    pub name: String,
    pub uuid: String,
    pub skin_url: Option<String>,
    pub access_token: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct PlaySession {
    pub started_at: u64,
    pub ended_at: u64,
    pub seconds: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct ModeState {
    pub installed: bool,
    pub version: Option<String>,
    pub installed_at: u64,
    pub hidden: bool,
    pub library: Option<bool>,
    pub playtime_secs: u64,
    pub last_played_at: u64,
    pub sessions: Vec<PlaySession>,
    pub playtime_migrated: bool,
    pub skipped_version: Option<String>,
    pub install_dir: Option<String>,
    pub library_dirty: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct PendingPlaytime {
    pub user_id: String,
    pub mode_id: String,
    pub session_id: String,
    pub seconds: u64,
    pub started_at: u64,
    pub ended_at: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct SyncState {
    pub library_seeded: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct RemoteCache {
    pub fetched_at: u64,
    pub modes: Vec<Mode>,
}

pub type ModeStates = HashMap<String, ModeState>;
