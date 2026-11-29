# Lavunio

**Lavunio** — лаунчер модпаков Minecraft для Windows 10/11: каталог режимов, библиотека, профили, друзья, команды, скины и автоматические обновления.

[![Build](https://github.com/tommy-whinston/Lavunio/actions/workflows/build.yml/badge.svg)](https://github.com/tommy-whinston/Lavunio/actions/workflows/build.yml)
[![License](https://img.shields.io/badge/license-Apache--2.0-blue.svg)](LICENSE)
[![Latest release](https://img.shields.io/github/v/release/tommy-whinston/Lavunio)](https://github.com/tommy-whinston/Lavunio/releases)

Планы и ближайшие задачи — в [ROADMAP.md](ROADMAP.md).

## Возможности

- Каталог модпаков с поиском и рекомендацией дня.
- Личная библиотека: установка, обновление и запуск сборок.
- Синхронизация библиотеки и наигранного времени с аккаунтом; офлайн-изменения отправляются позже.
- Один уникальный ник для входа, поиска игроков, профиля и Minecraft.
- Профиль игрока, скины, друзья и личные сообщения.
- Команды: участники, роли, приглашения и настройки.
- Тёмная, светлая и системная темы.
- Тихие звуки интерфейса и аккуратные анимации.
- Проверка обновлений лаунчера каждые 5 минут и автообновление.

## Скачать

- **Установщик (рекомендуется):** [Lavunio Setup](https://github.com/tommy-whinston/Lavunio/releases/latest)
- **Портативная версия:** `Lavunio.exe` из последнего релиза.

Установщик ставит приложение в `%LOCALAPPDATA%\Lavunio`, создаёт ярлык и точку удаления. Портативная версия требует папку, в которую можно писать: иначе автообновление не сможет заменить файл.

## Технологии

- **Tauri 2** + Rust, WebView2;
- ванильный JavaScript, HTML и CSS без фронтенд-фреймворка;
- PostgreSQL + Rust/Axum в [Lavunio-API](https://github.com/tommy-whinston/Lavunio-API);
- authlib-injector для входа в Minecraft через аккаунт Lavunio.

## Разработка

Требования:

- Windows 10/11 x64;
- Node.js 22+;
- Rust stable (MSVC) и Visual Studio Build Tools с C++;
- WebView2 Runtime;
- Java — для запуска Minecraft.

```powershell
npm ci
npm run dev
```

Проверки:

```powershell
npm run test:headless
npm run smoke
```

Сборка портативной версии и установщика:

```powershell
build-installer.bat
```

Результат: `Lavunio.exe`, `Lavunio Setup.exe` и NSIS-установщик в `src-tauri/target-msvc/release/bundle/nsis/`.

## CI и релиз

GitHub Actions собирает и тестирует проект в `.github/workflows/build.yml`. Workflow запускается вручную, по тегу `v*` и в pull request, собирает портативную версию и NSIS-установщик и загружает артефакты.

Локальный релиз:

```powershell
npm run release -- --version 0.23.91 --notes "Что изменилось"
```

Скрипт требует чистый git, закрытый лаунчер и ключ подписи обновлений в `~/.lavunio/release-signing-key.pem`. Он собирает установщик, подписывает манифест обновления, создаёт тег и публикует GitHub Release.

## Код-подпись

Бинарные файлы Lavunio пока **не подписаны Authenticode**. Заявка в **SignPath Foundation** не была одобрена: программа требует более заметного публичного проекта. Варианты — платная подписка SignPath, другой OV/EV-сертификат или повторная заявка после роста проекта. Подготовка CI и инструкция — в [docs/SIGNING.md](docs/SIGNING.md).

## Структура

```text
src/                 интерфейс лаунчера
src-tauri/           Tauri-приложение, Rust-команды, игра и обновления
tools/               headless-тесты, smoke, скриншоты, релиз
docs/                документация по аккаунтам, командам, публикации и подписи
.github/workflows/   CI, uptime API и сборка для SignPath
```

## API

Серверная часть: [tommy-whinston/Lavunio-API](https://github.com/tommy-whinston/Lavunio-API).  
Публичный API: [api.lavunio.pro](https://api.lavunio.pro).

## Лицензия

Проект распространяется по [Apache License 2.0](LICENSE).

Lavunio не связан с Mojang Studios или Microsoft. Minecraft — торговая марка Mojang Studios.
