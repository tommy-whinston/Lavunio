# Lavunio: план реорганизации и рефакторинга

Статус: план, не начатая реализация.
Область: лаунчер `Lavunio` и бэкенд `Lavunio-API`.
Стратегия: модульный монолит, инкрементальные изменения, без переписывания с нуля.

## 1. Короткий вердикт

Кодовая база не выглядит как «всё плохо». Это нормальный быстро выросший соло-проект:
уже есть ES-модули, фичевые папки, i18n, миграции, интеграционные тесты API,
headless-тесты интерфейса, CI и подписанные обновления. Предыдущий этап разбиения
монолита выполнен: `app.js` и `commands.rs` уже не те, что были раньше.

Если смотреть глазами опытного разработчика, основные претензии будут не к стилю,
а к предсказуемости и границам:

- контракт между frontend и Rust описан вручную в 155 методах `bridge.js`;
- бизнес-логика и SQL живут прямо в HTTP-роутах;
- есть файлы на 1000+ строк и глобальное состояние на 115 полей;
- безопасность и качество держатся на дисциплине, а не на автоматических проверках;
- часть операций с БД не транзакционна;
- CI не проверяет линтеры, форматирование и типы.

Отдельно аудит API нашёл критические баги прав и целостности: эскалация до
владельца команды, обход подтверждения email через Yggdrasil, доверие к
клиентским хэшам загружаемых сборок и пропажа опубликованного режима при
обновлении. Аудит лаунчера — критическое удаление папок через `mode_id`
(например, `"."` удаляет весь каталог игры), гонку игровых задач и установку
без транзакции. Они вынесены в разделы 3.0–3.2 и должны быть закрыты до
косметического рефакторинга.

Это лечится модульным рефакторингом. Полный rewrite на React/Next/microservices
не нужен и будет дороже, чем навести порядок в текущей архитектуре.

## 2. Метрики текущего состояния

| Область | Факт |
|---|---|
| Frontend | 51 JS-файл, ~12 700 строк; 38 CSS-файлов, ~6 800 строк; 2 HTML-файла, ~1 400 строк |
| Крупнейшие frontend-файлы | `src/index.html` — 1369 строк; `src/features/teams/index.js` — 1202; `src/features/detail/actions.js` — 734; `src/app.js` — 722 |
| Состояние | `src/core/state.js` — один объект `S` на 115 полей |
| IPC | 156 Tauri-команд; 155 методов в `src/bridge.js`; типы не описаны |
| Рендеринг | 68 вызовов `innerHTML` в JS |
| Rust лаунчера | 21 файл, ~7 350 строк; 156 команд, 114 из них `Result<Value, String>`; 56 `lock().unwrap()`; 13 тестов |
| Крупнейшие Rust-файлы лаунчера | `game.rs` — 1063 строки; `net.rs` — 1044; `update.rs` — 565 |
| API | 35 файлов, ~12 400 строк; 135 handlers; 116 зарегистрированных маршрутов |
| SQL | 317 вызовов `sqlx::query*`; из них 27 — кортежи `query_as::<_, (...)>` |
| Крупнейшие API-файлы | `routes/teams.rs` — 1347; `legal.rs` — 1163; `models.rs` — 1099; `routes/publisher.rs` — 951; `routes/auth.rs` — 939 |
| Тесты API | 4 интеграционных файла, ~2 260 строк; 21 `sqlx::test`; 0 тестов `/v1/teams` |
| Тесты лаунчера | headless-сценарии + 13 Rust-тестов |

Сильные стороны, которые нужно сохранить:

- нет циклических импортов между JS-модулями;
- фичевая структура уже есть, её нужно довести до конца, а не ломать;
- API покрыт интеграционными тестами по основным сценариям;
- обновления лаунчера подписываются Ed25519 и проверяются по SHA-256;
- миграции БД ведутся последовательно;
- релизный процесс автоматизирован.

## 3. Главные проблемы

### 3.0. Критические баги, найденные аудитом API

Их нужно исправить отдельными небольшими PR до структурного рефакторинга.
Это не про стиль: это реальные дыры в правах и целостности данных.

- **C1. Эскалация до владельца команды.** `invite` и `set_member_role`
  запрещают назначать только `admin`, но не `owner` (`routes/teams.rs:438`,
  `606`). `transfer` доверяет строке `owner` (`855-866`). Админ команды или
  роль с `manage_members` может выдать себе/сообщнику `owner` и забрать
  команду. Исправление: `owner` назначается только через `transfer`;
  запретить роль с именем `owner` в `create_role`; добавить инвариант
  «один владелец» и тесты.
- **C2. Обход подтверждения email через Yggdrasil.**
  `POST /authserver/authenticate` проверяет пароль, но не `email_verified_at`
  (`routes/game_auth.rs:279-316`), хотя обычный login проверяет
  (`routes/auth.rs:363-374`). Непроверенный аккаунт получает игровую сессию.
  Исправление: требовать подтверждённый email в `authenticate`/`refresh`;
  добавить негативные тесты.
- **C3. Целостность сборок.** `complete_asset` доверяет `sha256` от клиента
  (`routes/publisher.rs:684-702`); `submit_release` сканирует только первый
  архив и пропускает split-архивы (`733-756`); ассеты можно менять после
  отправки на модерацию (`428-431`, `575-579`, `663-667`). Исправление:
  считать хэш на сервере, сканировать все архивы, блокировать ассеты после
  submit, перепроверять при approve.
- **C4. HTML с API-домена и 512 МБ в памяти.** `upload_asset` принимает
  тело целиком (`routes/mod.rs:218-229`, `publisher.rs:546-638`), а `ServeDir`
  отдаёт загруженные файлы с API-домена (`lib.rs:154-158`); расширение
  сохраняется (`storage.rs:285-305`), MIME не проверяется. Исправление:
  стриминг, allowlist типов, перекодирование картинок, отдельный CDN-домен,
  `X-Content-Type-Options: nosniff`.
- **C5. Пропажа опубликованного режима при обновлении.** `submit_release`
  ставит режиму `pending` (`publisher.rs:789-796`), каталог показывает только
  `published` (`catalog.rs:185-204`), а reject возвращает `draft`
  (`admin.rs:545-563`). Исправление: не переводить режим в `pending`, если
  есть опубликованный релиз; отклонять только релиз, а не режим.
- **C6. Скоупы API-токенов не работают.** `scopes` пишутся
  (`auth.rs:544-547`, `561-601`), но `require_session` их не читает
  (`240-261`); у токенов нет `expires_at`/`revoked_at`
  (`migrations/0001_init.sql:161-169`). Исправление: скоупы, срок жизни,
  отзыв, привязка к маршрутам.
- **C7. Rate limit обходится и может сам стать DoS.** `client_ip` верит
  первому `X-Forwarded-For` (`auth.rs:321-337`); map лимитера растёт без
  жёсткого предела (`rate_limit.rs:77-89`); Argon2 не ограничен семафором
  (`auth.rs:179-207`); `/authserver/authenticate` лимитируется по username,
  не по IP (`game_auth.rs:260-274`). Исправление: trusted proxy, IP+аккаунт,
  LRU/Redis, семафор, `Retry-After`.
- **C8. N+1 на публичном каталоге.** `mode_summary` делает 6 запросов на
  режим (`catalog.rs:113-183`), цикл каталога — `catalog.rs:334-337`;
  `limit=100` даёт ~600 запросов. Исправление: агрегирующий read-model,
  `LATERAL`/`json_agg`, кэш, cursor pagination.
- **C9. Тесты не покрывают самое опасное.** Нет ни одного теста `/v1/teams`
  (grep по `tests/` — 0), publisher-flow идёт под admin-токеном
  (`tests/api.rs:511-514`), нет теста S3 complete и негативных тестов
  Yggdrasil. Исправление: матрица ролей, тесты загрузок, unverified-пользователь.

### 3.1. Критические и высокие находки frontend

- **F1. Публикатор и модерация недоступны из навигации.** В `index.html`
  есть только store/library/team/admin; `#side-publisher` и `#side-moderator`
  отсутствуют. `updatePublisherNav`/`updateModerationNav` пытаются их скрыть,
  но это no-op (`app.js:697-736`). Headless-тесты вызывают
  `LavunioDebug.showSection('publisher')` напрямую, поэтому не ловят регрессию.
  Исправление: route table + nav entries; тест, кликающий каждую видимую вкладку.
- **F2. Refresh сессии может воскресить logout.** `refreshLavunioStatus`
  (`account/index.js:108-122`) вызывается при открытии аккаунта и фокусе окна;
  после logout старый in-flight запрос может снова записать пользователя.
  Исправление: session epoch/AbortController, единый session store.
- **F3. `id`, `slug` и `username` путаются.** Team page передаёт `mode.slug`
  в `openDetail` (`teams/index.js:1100`), а `modeById` ищет только `id`
  (`modes.js:119-123`); publisher инвалидирует кэш новостей по slug
  (`publisher/index.js:439`), а кэш ключуется по id (`news/index.js:24`);
  follows хранит username, а сравнивается с id (`store/view.js:315-317`,
  `detail/actions.js:434`). Исправление: канонические ключи и фикстуры,
  где id/slug/username различаются.
- **F4. Тесты обходят реальный bridge.** Mock определяет ~59 из 159 команд,
  а Proxy возвращает `undefined` для неизвестных; `bridge.js` не загружается
  без Tauri; фикстуры используют `id = slug = username`. Исправление:
  strict mock, который падает на неизвестной команде; контрактный тест bridge;
  фикстуры с разными значениями; unit-тесты core.
- **F5. Два дерева i18n и эвристический перевод.** `i18n/index.js` импортирует
  legacy `en.js` (822 фразы), `patterns.js` (84 паттерна) и keyed-локали;
  815 legacy-ключей дублируют RU. Исправление: одно keyed-дерево, явный
  `serverText` map, удаление legacy после миграции, проверка неиспользуемых ключей.
- **F6. Тихие no-op из-за устаревших DOM-контрактов.** Шесть `els`-полей
  равны null (`side-lib-count`, `side-installed-count`, `team-stat-mine`,
  `detail-team`, `store-news`, `store-news-list`), поэтому счётчики и новости
  молча не работают; `S.teamRoles` используется, но не объявлен; pause/retry/
  remove/clear в downloads недостижимы. Исправление: падать на отсутствующем ID
  в dev-режиме, удалить мёртвый код и состояние, route table.

### 3.2. Критические находки лаунчера

- **L1. Удаление произвольных папок через `mode_id`.** `game::uninstall`
  отбрасывает только пустую строку, `..`, `/` и `\` (`game.rs:315-327`).
  `"."` проходит, `base.join(".")` — это `base`, поэтому удаляются
  `base/games` и весь `base`. `"games"`, `"mods"`, `"versions"` удаляют
  общие папки. `resolve_game_dir` при первом запуске переносит
  `base/<mode.id>` в `base/games/<mode.id>` (`329-342`), поэтому режим с id
  `mods` утащит общую папку модов. `settings_save` принимает произвольный
  `dir` (`commands/system.rs:136-149`). Исправление: `ModeId` newtype,
  reserved-name deny list, canonical prefix checks, только `games/<id>`,
  убрать legacy-fallback, тесты для `.`, `mods`, `games`.
- **L2. Webview полностью доверяет 156 командам.** CSP выключен, глобальный
  Tauri API включён (см. P0), а команды позволяют читать/загружать
  произвольные файлы (`commands/publisher.rs`, `commands/game.rs`), подменять
  `java_path` и запускать его (`commands/system.rs:136-149`,
  `game.rs:985-998`), ставить обновление по URL/SHA из frontend
  (`update.rs:460-520`). Исправление: отдельные capabilities для main/tray,
  opaque file handles вместо путей, per-command authorization, allowlist URL.
- **L3. Гонка игровых задач.** Проверка `active_game` и установка флага
  разнесены через несколько `await` (`commands/game.rs:253-327`): два запуска
  могут пройти проверку, второй перезаписывает cancel handle. Паника в потоке
  оставляет флаг навсегда. `publisher_busy` устроен так же
  (`commands/publisher.rs:355-378`). Исправление: `JobManager` с
  `compare_exchange` и RAII-guard, `CancellationToken`, событие `game_status`.
- **L4. Установка не транзакционна.** Старые файлы удаляются до скачивания
  нового архива (`net.rs:860-874`), распаковка идёт прямо в `game_dir`
  (`957-972`), хэш архива опционален. При ошибке sync play может продолжить
  запуск с локальным манифестом (`game.rs:264-273`). Исправление: staging,
  полная проверка, атомарная замена, маркер in-progress и восстановление.
- **L5. Недоверенная цепочка сборки.** Манифесты сборок приходят из API без
  подписи; `ArchivePart.sha256` и `ArchiveMeta.sha256` — `Option`
  (`net.rs:431-448`, `957-964`); распаковка без лимитов на размер и число
  файлов (`809-836`); выбирается первый опубликованный релиз по порядку
  массива, а не по версии (`515-607`). Исправление: подписанные build-манифесты,
  обязательные SHA-256, лимиты, точное совпадение версии.
- **L6. `disk_info` блокирует store.** Синхронная команда рекурсивно обходит
  всю библиотеку, держа `state.store.lock()` (`commands/system.rs:79-114`).
  `modes_cached` и `state_get` тоже синхронные. Исправление: снимок под
  локом, отпустить лок, `spawn_blocking`, кэш размеров.
- **L7. `Store` — god object, 56 `lock().unwrap()`.** `read_json` не отличает
  отсутствующий файл от битого (`util.rs:20-23`), битые настройки молча
  заменяются дефолтами (`store.rs:99-123`), ошибки сохранения игнорируются,
  миграция legacy-аккаунтов неполная. Исправление: репозитории, schema version,
  backup corrupt-файла, poison-free locks, логирование ошибок.
- **L8. `install_update` обходит проверенный манифест.** Команда принимает
  URL/SHA из frontend и проверяет только префикс GitHub и формат SHA
  (`update.rs:460-520`); версия в подписи сравнивается сама с собой
  (`150-156`); временные файлы предсказуемы; код выхода установщика не
  проверяется (`416-458`). Исправление: проверять подпись внутри install,
  брать URL/SHA только из неё, anti-rollback, уникальный temp, exit code,
  rollback.
- **L9. `build.rs` отслеживает только 4 файла.** `index.html`, `styles.css`,
  `app.js`, `bridge.js` (`build.rs:3-13`); изменения в `src/features/**`,
  `src/i18n/**`, `src/styles/**` могут не пересобрать Rust-часть и выпустить
  старый frontend. Исправление: рекурсивный watch `../src` + CI-проверка
  совпадения версий.

### P0 — безопасность и надёжность

1. **CORS полностью открыт.** `CorsLayer::permissive()` в `src/lib.rs`.
   Для API с авторизацией это лишняя поверхность атаки. Нужен allowlist origin
   из конфига, отдельно для продакшена и разработки.

2. **CSP в Tauri отключён.** В `src-tauri/tauri.conf.json` стоит `"csp": null`,
   при этом включён `withGlobalTauri`. Любая XSS-уязвимость во frontend получает
   доступ к IPC-командам. Нужен CSP с явными `connect-src`, `img-src`, `script-src`.

3. **Доверие к `X-Forwarded-For` без настройки прокси.**
   `auth::client_ip` берёт первый заголовок `X-Forwarded-For`. Если API доступен
   напрямую, клиент может подделать IP и обойти rate limit. Нужен trusted proxy
   или использование `ConnectInfo` с проверкой источника.

4. **Rate limit и login-challenges в памяти процесса.**
   При рестарте или нескольких инстансах лимиты и коды подтверждения теряются.
   Для текущего одного инстанса это допустимо, но должно быть явно задокументировано
   и вынесено в общий store при масштабировании.

5. **Миграции не останавливают запуск.** `db::migrate` при ошибке пишет warning
   и продолжает работу (`src/db.rs`). В продакшене это может привести к работе
   на несовместимой схеме. Нужен fail-fast в production и явный dev-режим.

6. **56 `lock().unwrap()` в рабочем коде лаунчера.** Часть `unwrap()` — тесты,
   но 56 захватов мьютекса паникуют при отравлении, после чего приложение
   становится нерабочим до перезапуска. 114 команд возвращают
   `Result<Value, String>`: ошибки нельзя обработать по типу, только показать
   текст. Плюс внешние артефакты: authlib-injector скачивается по фиксированному
   URL без проверки SHA-256 (`game.rs:806-847`), а zip распаковывается без
   лимита на распакованный размер (`net.rs:809-835`).

7. **Нет транзакций в многошаговых операциях API.**
   Пример: `publisher::create_mode` (`src/routes/publisher.rs:211-275`) вставляет
   режим, авторов и теги отдельными запросами. Ошибка на середине оставит
   частично созданный режим. Часть операций команд уже использует транзакции,
   но покрытие неравномерное: нужно проверить каждый многошаговый handler
   publisher, assets и teams.

### P1 — архитектура и границы

8. **Плоский IPC-контракт.** 156 Tauri-команд и ~159 методов/ключей
   `bridge.js` синхронизируются вручную; 17 команд не используются, а 49 ошибок
   глотаются через `catch (_) {}`. Опечатка в имени команды или формы payload
   ловится только в рантайме. Нужен типизированный слой `platform/tauri`
   и генерация типов из Rust.

9. **SQL и бизнес-логика в HTTP-роутах.** 317 запросов в `src/routes/*` и корневых
   модулях. `routes/teams.rs` — 1347 строк, `routes/publisher.rs` — 951.
   Роут должен разбирать запрос, проверять доступ и вызывать сервис, а не собирать
   SQL и permission-правила. Плюс 110 из 135 handlers принимают `HeaderMap`
   и вручную вызывают `auth::require_user` — авторизация не видна в сигнатуре.

10. **`models.rs` смешивает DB-строки, DTO запросов и DTO ответов.** 1099 строк,
    всё в одном файле. Из-за этого сложно понять, что является контрактом API,
    а что — внутренней моделью.

11. **Frontend-модули-боги.** `teams/index.js` содержит view, действия, загрузку,
    роли, приглашения и страницу команды. `app.js` — навигацию, shell, биндинги
    и обработку карточек. `index.html` — разметку всех экранов и модалок.

12. **Глобальное состояние `S`.** 112–115 полей без владельцев и инвариантов;
    27 модулей импортируют `S`, найдено 373 прямых присваивания, 23 поля
    пишутся более чем из одного файла. Любая фича может писать в любое поле.
    Нужны срезы состояния и функции обновления, а не прямой доступ ко всему объекту.

13. **Разметка и `innerHTML`.** 68 мест с `innerHTML`; часть использует
    `escapeHtml`, часть — нет. Нужен единый безопасный шаблонизатор или
    lint-правило, запрещающее вставку неэкранированных данных.

14. **`legal.rs` — 1163 строки HTML в Rust-константах.** Это не бизнес-логика.
    Шаблоны нужно вынести в `templates/legal/*.html` и подключать через
    `include_str!`.

### P2 — качество и сопровождение

15. **Нет автоматических ворот качества.** В CI лаунчера нет ESLint/Prettier/
    Stylelint/`tsc`, в CI API нет `clippy`. `cargo fmt --check` в API есть,
    в лаунчере — нет. Форматирование списка команд в `main.rs` уже поехало.

16. **Тесты не покрывают контракты и матрицу прав.** Есть счастливые пути,
    но нет системной проверки: аноним / пользователь / владелец / админ,
    а также контрактных фикстур между API и лаунчером. Конкретно:
    **0 тестов `/v1/teams`**, publisher-flow идёт под admin-токеном,
    нет теста S3 complete и негативных тестов Yggdrasil. Headless-mock
    определяет ~59 из 159 команд и молча возвращает `undefined` для остальных,
    а `bridge.js` в тестах вообще не загружается.

17. **Нет OpenAPI и машиночитаемого описания API.** Новый клиент или разработчик
    вынужден читать 135 handlers.

18. **Ошибки API — просто текст на русском.** Нет стабильных кодов, по которым
    frontend может локализовать сообщение. `src/i18n/en.js` с 822 фразами
    и `patterns.js` с 84 паттернами — по сути второе дерево локалей; 815 ключей
    дублируют RU. Заодно стоит убрать глобальный `window.I18n` и использовать
    импортируемый модуль i18n.

19. **CSS без слоёв и с разными breakpoints.** 38 файлов и 6764 строки;
    18 разных media conditions, 78 селекторов определены более чем в одном
    файле, `theme.css` — финальный override-слой, а `sidebar.css` импортируется
    при отсутствии `#sidebar`. Специфичность и порядок держатся на дисциплине.

20. **Несогласованный API-дизайн.** `GET /v1/teams/{slug}` работает по slug,
    а `PUT/DELETE` — по UUID (`routes/mod.rs:93-99`); нет endpoint'ов
    редактирования режима и релиза; `LoginResponse` — `#[serde(untagged)]`
    (`models.rs:1152-1158`), поэтому клиент угадывает форму ответа;
    create возвращает 200 вместо 201.

## 4. Целевая архитектура

### 4.1. Лаунчер: frontend

```text
src/
  main.js                     # только bootstrap
  app/
    shell.js                  # каркас окна, навигация, горячие клавиши
    router.js                 # переключение экранов
    services.js               # явные зависимости между фичами
  core/
    state/                    # срезы состояния + update-функции
    dom.js                    # $, escapeHtml, безопасные шаблоны
    format.js
    permissions.js
    events.js
  platform/
    tauri/
      client.js               # invoke + нормализация ошибок
      window.js
      catalog.js
      teams.js
      publisher.js
      ...
      types.js                # JSDoc/TS-типы IPC
  features/
    teams/
      index.js                # публичный API фичи
      view.js
      actions.js
      settings.js
      roles.js
      members.js
      page.js
      api.js
    catalog/
    detail/
    library/
    publisher/
    moderation/
    ...
  ui/                         # modal, toast, select, textarea
  styles/
  i18n/
```

Правила:

- `features/*` не импортируют друг друга напрямую; связи идут через `app/services.js`
  или события.
- Только `platform/tauri` знает про `window.__TAURI__` и `window.tm`.
- `core/state` — не один объект `S`, а набор срезов с функциями обновления.
- `index.html` — только оболочка; разметка фич — в шаблонах фич.
- i18n — импортируемый модуль, без глобального `window.I18n`.
- Новый код — с JSDoc-типами; затем постепенный переход на TypeScript.

### 4.2. Лаунчер: Rust

```text
src-tauri/src/
  main.rs
  app.rs                      # сборка Tauri, tray, окна
  state.rs
  error.rs                    # thiserror + коды ошибок
  commands/
    mod.rs
    window.rs
    catalog.rs
    account.rs
    teams.rs
    publisher.rs
    admin.rs
    game.rs
    library.rs
    update.rs
  domain/
    modes.rs
    settings.rs
    playtime.rs
    manifest.rs
  services/
    catalog.rs
    build_sync.rs             # staging → verify → atomic swap
    download.rs               # resumable, retries, caps
    game/
      mod.rs
      job.rs                  # JobManager, RAII guard, cancellation
      java.rs
      loader.rs               # mc-launcher-core adapter
      install.rs
      launch.rs
      verify.rs
      authlib.rs
    updater/
      mod.rs
      check.rs
      manifest.rs             # Ed25519 + version binding
      install.rs              # verify before execute, rollback
      portable.rs
    playtime.rs
  infra/
    fs/
      atomic.rs               # temp + rename, fsync
      json.rs                 # NotFound vs Corrupt
      safe_path.rs            # ModeId, safe_join, prefix checks
    http.rs
    download.rs
    archive.rs
    paths.rs
    store.rs
    secrets.rs
    logging.rs
```

Правила:

- команда — тонкая обёртка: валидация входа, вызов сервиса, маппинг ошибки;
- сервисы не знают про Tauri;
- infra не знает про бизнес-правила;
- ошибки — типизированные, с кодом и сообщением;
- никаких `unwrap()` в рабочем коде;
- блокирующий IO — только через `spawn_blocking`;
- `ModeId`/`SafePath` newtypes; сырой `mode_id` не попадает в путь;
- один `JobManager` с RAII-guard на game/update/publisher;
- установка — staging + проверка + атомарная замена;
- один HTTP-клиент, один downloader, один uploader; URL только HTTPS
  и из allowlist, токен — только на API-origin.

### 4.3. API

```text
src/
  main.rs
  app.rs                      # Router, middleware, state
  config.rs
  error.rs                    # ApiError + код + HTTP status
  auth/
    mod.rs                    # AuthUser, AdminUser, extractors
    password.rs
    tokens.rs
  infra/
    db.rs
    storage.rs
    mail.rs
    metrics.rs
    rate_limit.rs
  features/
    auth/
      mod.rs
      routes.rs
      service.rs
      repo.rs
      dto.rs
    teams/
    publisher/
    catalog/
    library/
    community/
    admin/
    ...
  legal/
    mod.rs
    templates/
      terms_ru.html
      terms_en.html
      ...
```

Правила:

- `routes.rs` — только HTTP: extractors, status codes, вызов сервиса;
- `service.rs` — бизнес-правила, permissions, транзакции;
- `repo.rs` — SQL и маппинг строк;
- `dto.rs` — serde-контракты; DB-модели не торчат наружу;
- все многошаговые записи — в транзакции;
- авторизация — через extractor, а не через `HeaderMap` в каждом handler;
- ошибки — `{ code, message, details?, requestId }`;
- миграции — fail-fast в production;
- конфиг — с валидацией обязательных полей;
- S3, почта и rate limit — за трейтами/адаптерами, чтобы тестировать без облака.

### 4.4. Контракты

- **IPC:** `tauri-specta` или `ts-rs` генерирует TypeScript-типы из Rust-команд.
  До миграции — JSDoc-типы в `platform/tauri/types.js` и runtime-валидация.
- **HTTP:** OpenAPI (`utoipa`) для API; контрактные фикстуры для тестов лаунчера.
- **Версионирование:** `/v1` не ломаем; новые поля — additive; удаление — через
  deprecation window и telemetry.

## 5. Дорожная карта

Оценки — для одного разработчика, знакомого с кодом. Волны можно частично
параллелить, но нельзя начинать следующую, не закрыв ворота предыдущей.

| Волна | Срок | Зависит от | Главный результат |
|---|---:|---|---|
| 0. Ворота качества | 2–3 дня | — | CI проверяет формат, линтеры и базовые типы |
| 1. Безопасность | 1 неделя | Волна 0 | Закрыты CORS/CSP/IP/миграции, есть матрица прав |
| 2. Границы API | 2 недели | Волна 1 | Тонкие routes, сервисы и repo, транзакции |
| 3. Границы лаунчера | 2 недели | Волна 0 | Фичи разбиты, IPC вынесен в platform |
| 4. Типы и контракты | 1–2 недели | Волны 2–3 | Сгенерированные типы IPC/API, контрактные тесты |
| 5. Полировка | постоянно | Волна 4 | CSS, a11y, производительность, наблюдаемость |

Итого до четвёртой волны — примерно 6–8 недель без остановки релизов.
Волны 2 и 3 можно вести параллельно, если хватает рук.

### Волна 0. Ворота качества и карта архитектуры (2–3 дня)

Задачи:

- добавить `.editorconfig`, `.nvmrc`, `rust-toolchain.toml`;
- ESLint + Prettier + Stylelint для лаунчера, скрипты `lint`, `format`, `check`;
- `cargo fmt --check` и `clippy -D warnings` в оба CI;
- `tsc --noEmit` с `allowJs`/`checkJs` для `core` и `platform` (постепенно);
- добавить `docs/ARCHITECTURE.md` и ADR-001 «модульный монолит, без rewrite»;
- зафиксировать бюджеты файлов и правила зависимостей.

Результат: CI не пропускает код, который нарушает базовую гигиену.

Риск: низкий. Это почти не меняет поведение.

### Волна 1. Безопасность и надёжность (1 неделя)

Задачи:

- hotfix C1–C7 и L1–L4, L8: owner escalation, email verification, upload
  integrity, mode status, token scopes, rate limit, path traversal, job guard,
  transactional install, updater;
- CORS allowlist из `ALLOWED_ORIGINS`;
- CSP в `tauri.conf.json`, убрать `withGlobalTauri` после появления typed bridge;
- trusted proxy / корректный client IP;
- fail-fast миграции и валидация production-конфига;
- auth extractor (`AuthUser`, `AdminUser`, `OptionalUser`);
- матрица тестов прав для всех мутирующих роутов;
- заменить `unwrap()` в рабочих путях лаунчера;
- защитить `/v1/metrics` или вынести его на внутренний порт;
- добавить негативные тесты загрузок (размер, MIME, path traversal).

Результат: известные дыры закрыты, ошибки прав ловятся тестами.

Риск: средний, потому что меняется авторизация. Смягчение — сначала тесты,
потом перенос handler'ов по одному.

### Волна 2. Границы API (2 недели)

Порядок:

1. `models.rs` → DTO по фичам; общие `UserSummary`, `Tag`, `Page`.
2. `legal.rs` → HTML-шаблоны.
3. `teams` → `features/teams/*`: 25 handlers, 1347 строк.
4. `publisher` → `features/publisher/*`: 12 handlers, 951 строка.
5. `auth` и `game_auth` → отдельные модули.
6. `admin`, `community` — после первых трёх.

Внутри каждого среза:

- вынести SQL в `repo.rs`;
- вынести permissions/бизнес-правила в `service.rs`;
- обернуть многошаговые записи в транзакции;
- заменить кортежи `query_as::<_, (...)>` на именованные строки;
- добавить тесты на авторизацию и конфликтные сценарии.

Результат: роуты становятся тонкими, SQL — тестируемым, модели — читаемыми.

Риск: средний. Двигаться вертикальными срезами, не трогая все роуты сразу.

### Волна 3. Границы лаунчера (2 недели)

Порядок:

1. `features/teams/index.js` → view/actions/settings/roles/members/page/api.
2. `app.js` → `app/shell.js`, `app/router.js`, `app/services.js`.
3. `index.html` → shell + шаблоны фич.
4. `features/publisher`, `moderation`, `account`, `detail` — по тому же принципу.
5. `game.rs` → `game/{java,install,launch,verify,authlib}.rs`.
6. `net.rs` → `http/api/download/archive`.
7. `bridge.js` → `platform/tauri/*` по доменам.
8. `S` → срезы состояния с функциями обновления.
9. `window.I18n` → импорты из `i18n/index.js`.
10. Route table + nav entries: вернуть publisher/moderation.
11. Session epoch/AbortController для `refreshLavunioStatus`.
12. Канонические ключи `id`/`slug`/`username` + фикстуры, где они разные.

Результат: файлы < 400–600 строк, у фич явные границы, IPC типизирован.

Риск: высокий, если делать всё сразу. Только move-only коммиты и релизы
маленькими порциями.

### Волна 4. Типы и контракты (1–2 недели)

Задачи:

- `tauri-specta`/`ts-rs` для IPC-типов;
- OpenAPI для API и генерация клиентских типов;
- контрактные фикстуры: реальные ответы API → mock для headless-тестов;
- Vite + TypeScript: сначала `allowJs`/`checkJs`, затем перевод модулей на `.ts`;
- Vitest для чистых функций и состояния;
- Playwright/WebDriver для критических сценариев, если получится стабильно
  автоматизировать Tauri.

Результат: ошибки контракта ловятся на сборке, а не в проде.

Риск: средний. Vite/TS трогает сборку и релиз — делать отдельным PR.

### Волна 5. Полировка (постоянно)

- CSS layers, единые breakpoints, токены;
- доступность (focus, aria, контраст);
- производительность (размер бандла, ленивые экраны);
- наблюдаемость (request ID, метрики, алерты);
- документация и ADR;
- удаление оставшихся `innerHTML`-рисков.

## 6. Первый спринт и hotfix

### 6.1. Hotfix (1–3 дня, до структурного рефакторинга)

1. **Owner escalation.** Запретить `owner` в `invite` и `set_member_role`;
   оставить только `transfer`. Запретить создание роли с именем `owner`.
   Добавить тесты: admin не может выдать owner, custom-роль не может
   самоэскалироваться, owner может передать владение.
2. **Email verification.** Требовать `email_verified_at IS NOT NULL` в
   `/authserver/authenticate`, `/authserver/refresh` и `/authserver/signout`.
   Негативный тест: неподтверждённый пользователь не получает игровую сессию.
3. **Upload integrity.** Считать SHA-256 на сервере при `complete`; разрешить
   ровно один архив на релиз; сканировать все архивы и части; запретить
   изменение ассетов после `submit`; перепроверять при `approve`.
4. **Mode status.** Не переводить опубликованный режим в `pending` при
   отправке обновления; при reject отклонять только релиз. Тест:
   published mode + pending update + reject → режим остаётся в каталоге.
5. **API tokens.** Добавить `expires_at`, `revoked_at`, проверку scopes;
   отзывать токены при смене пароля. Если это долго — временно запретить
   token-auth для всего, кроме publisher-flow в CI.
6. **Rate limit.** Trusted proxy, лимит по IP + аккаунту, жёсткий предел map,
   семафор вокруг Argon2, `Retry-After`; тест на подделку `X-Forwarded-For`.
7. **Upload trust boundary.** Стриминг вместо 512 МБ `Bytes`, allowlist
   MIME/kind, перекодирование картинок, `nosniff` и `Content-Disposition`,
   выдача загрузок с отдельного origin.
8. **Launcher: path traversal.** `ModeId` newtype, reserved-name deny list,
   canonical prefix checks; `game_uninstall(".")`/`"games"`/`"mods"` не должны
   ничего удалять; тесты на эти id и на `settings_save` с корнем диска.
9. **Launcher: job guard.** `JobManager` с CAS-резервированием и RAII-guard
   для game/publisher; паника не должна навсегда блокировать операции.
10. **Launcher: updater.** Проверять подписанный манифест внутри
    `install_update`, брать URL/SHA только из него, проверять версию и exit code
    установщика; frontend не должен передавать произвольный URL.
11. **Launcher: store lock.** `disk_info`, `modes_cached`, `state_get` не должны
    держать `store` во время дисковых операций; снимок → отпустить лок →
    `spawn_blocking`.
12. **Launcher: transactional install.** Staging + проверка всех файлов +
    атомарная замена; при ошибке не запускать игру и не удалять старую версию.
13. **Regression tests.** Матрица ролей для `/v1/teams`, publisher-flow под
    автором (не admin), S3 complete, split-archive, unverified Yggdrasil,
    path traversal, double game start, corrupt JSON.
14. **Frontend hotfix.** Вернуть publisher/moderation в навигацию или удалить
    мёртвые views; исправить `id`/`slug`/`username`; добавить strict mock,
    который падает на неизвестной команде.

Критерий: каждый пункт закрыт тестом, релиз не сломан по поведению.

### 6.2. Инфраструктурный спринт (после hotfix)

1. Добавить `.editorconfig`, Prettier, ESLint, Stylelint и скрипты в `package.json`.
2. Добавить `cargo fmt --check` и `clippy -D warnings` в `.github/workflows`.
3. Добавить `rust-toolchain.toml` и `.nvmrc`.
4. Зафиксировать `docs/ARCHITECTURE.md` и этот план.
5. API: вынести CORS allowlist в `Config`.
6. API: сделать миграции fail-fast в production.
7. API: добавить auth extractor и перевести на него `library`.
8. API: добавить транзакцию в `publisher::create_mode` и тест на откат.
9. API: вынести `legal.rs` в шаблоны.
10. Лаунчер: заменить `unwrap()` в `Mutex::lock()` на helper.
11. Лаунчер: добавить CSP и проверить загрузку скинов/картинок.

Критерий готовности спринта: все пункты в CI, релиз не сломан, поведение
пользователя не изменилось.

### 6.3. Быстрые победы (можно параллельно)

- CSP + вынести inline theme boot из `index.html:7-13`.
- Вернуть publisher/moderation в навигацию или удалить мёртвые views.
- Объявить `S.teamRoles`, убрать 4 мёртвых поля состояния и 6 null-элементов.
- Исправить `id`/`slug`/`username` и ключи кэша новостей.
- Сделать headless-mock строгим: неизвестная команда — ошибка.
- Удалить 17 неиспользуемых bridge-команд и мёртвые download-функции.
- Лениво грузить `skinview3d.bundle.js` (466 КБ) при первом открытии скина.
- Объединить три `window.focus` listener'а и убрать лишние интервалы
  в `ui/select.js` и `ui/textarea.js`.
- Добавить `type="button"` 29 кнопкам и labels/aria для полей.
- `build.rs`: рекурсивно отслеживать `../src`; CI-проверка совпадения версий
  в `package.json`, `Cargo.toml`, `tauri.conf.json`.
- NeoForge: выбирать профиль по версии Minecraft, а не первый `neoforge-*`.
- Сохранять `installed`/`version` после успешного play, а не только install.
- Заменить оставшиеся `lock().unwrap()` на poison-recovering helper.
- Различать missing/corrupt JSON: битый файл — в `.bad`, не перезаписывать
  дефолтами молча.

## 7. Definition of Done

Для нового и изменённого кода:

- файл — до 400 строк (мягкий лимит), 600 — жёсткий;
- функция — до 60–80 строк;
- команда/route — до 40 строк, без SQL и бизнес-логики;
- нет `unwrap()`/`expect()` в рабочих путях;
- нет `innerHTML` с неэкранированными данными;
- многошаговые записи — в транзакции;
- у мутирующего route есть тест на доступ и валидацию;
- ошибка имеет стабильный код;
- изменение описано в PR и, если нужно, в ADR.

Для CI:

- `cargo fmt --check`;
- `cargo clippy -- -D warnings`;
- `cargo test`;
- `npm run lint`, `npm run format:check`;
- `tsc --noEmit` (после внедрения);
- headless-тесты;
- сборка лаунчера.

## 8. Метрики успеха

| Метрика | Сейчас | Цель через 2–3 месяца |
|---|---|---|
| Файлы > 600 строк | 10+ | 0 |
| `unwrap()` в рабочих путях Rust | ~99 всего | 0 |
| SQL вне `repo.rs` | 317 | 0 |
| Мутирующие routes без теста прав | неизвестно | 0 |
| IPC-методы без типов | 155 | 0 |
| `innerHTML` без безопасного шаблона | 68 | 0 |
| Время CI | ~? | < 15 минут |
| Покрытие критических сценариев API | основное | матрица ролей + конфликты |

## 9. Риски и как их снижать

1. **Рефакторинг ломает релизы.**
   — move-only коммиты, маленькие PR, тесты до переноса, релиз после каждой волны.

2. **Ломается совместимость API.**
   — только additive-изменения в `/v1`, deprecation window, контрактные тесты.

3. **Миграции БД портят данные.**
   — expand/contract, никаких destructive-миграций без бэкапа, сначала
   добавляем новое поле, потом переключаем код, потом удаляем старое.

4. **Рефакторинг затягивается.**
   — сначала P0/P1, косметика — потом; не смешивать с фичами.

5. **Потеря фокуса на продукте.**
   — каждая волна имеет измеримый результат; не больше одной крупной темы
   в одно время.

## 10. Что не делаем

- не переписываем frontend на React/Next/Svelte;
- не разбиваем API на микросервисы;
- не меняем SQLx на ORM;
- не делаем полный TypeScript-rewrite за один PR;
- не переносим оба репозитория в монорепо без отдельного решения;
- не трогаем команды и удаление режимов в рамках этого плана — это отдельная
  продуктовая задача.

## Приложение A. Горячие точки

| Файл | Строк | Что делать |
|---|---:|---|
| `src/index.html` | 1369 | вынести разметку экранов/модалок в шаблоны |
| `src/features/teams/index.js` | 1202 | разбить на view/actions/settings/roles/members/page/api |
| `src/features/detail/actions.js` | 734 | вынести загрузку, отзывы, обновления, действия |
| `src/app.js` | 722 | оставить bootstrap, остальное — в app/shell/router |
| `src/bridge.js` | 195 | `api/tauri.js` + доменные API-модули, типы, ошибки |
| `src/features/account/index.js` | 564 | session store, epoch/AbortController, auth views |
| `src/i18n/index.js` | 267 | одно keyed-дерево, убрать legacy `en.js`/`patterns.js` |
| `src-tauri/src/game.rs` | 1063 | java/install/launch/verify/authlib |
| `src-tauri/src/net.rs` | 1044 | http/api/download/archive |
| `src-tauri/src/update.rs` | 565 | оставить updater, вынести manifest/install |
| `Lavunio-API/src/routes/teams.rs` | 1347 | feature-срез teams |
| `Lavunio-API/src/legal.rs` | 1163 | HTML-шаблоны |
| `Lavunio-API/src/models.rs` | 1099 | DTO по фичам |
| `Lavunio-API/src/routes/publisher.rs` | 951 | feature-срез publisher + транзакции |
| `Lavunio-API/src/routes/auth.rs` | 939 | register/login/session/password |

## Приложение B. Порядок безопасного переноса

1. Зафиксировать поведение тестом.
2. Сделать move-only перенос без изменения логики.
3. Убедиться, что тесты и сборка зелёные.
4. Отдельным коммитом улучшить границы (вынести SQL/сервис).
5. Отдельным коммитом добавить типы/валидацию.
6. Выпустить релиз и проверить обновление.
