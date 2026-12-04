<p align="center">
  <img src="src-tauri/icons/128x128@2x.png" width="96" alt="Lunex logo">
</p>

<h1 align="center">Lunex</h1>

<p align="center">
  A Minecraft: Java Edition launcher with a Material 3 Expressive interface.
</p>

<p align="center">
  <a href="#english"><img src="https://img.shields.io/badge/English-1f6feb?style=for-the-badge" alt="English"></a>
  <a href="#russian"><img src="https://img.shields.io/badge/Русский-1f6feb?style=for-the-badge" alt="Русский"></a>
</p>

<p align="center">
  <img src="https://img.shields.io/badge/version-1.5.3-2ea043?style=flat-square" alt="Version 1.5.3">
  <img src="https://img.shields.io/badge/platform-Windows-0078D4?style=flat-square" alt="Windows">
  <img src="https://img.shields.io/badge/Tauri-2-24C8DB?style=flat-square" alt="Tauri 2">
  <img src="https://img.shields.io/badge/React-18-61DAFB?style=flat-square" alt="React 18">
  <img src="https://img.shields.io/badge/license-GPL--3.0--or--later-2ea043?style=flat-square" alt="License">
  <br><br>
  <a href="https://t.me/lunexlauncher" target="_blank" rel="noopener noreferrer">
    <img src="https://img.shields.io/badge/TELEGRAM-JOIN%20OUR%20CHANNEL-26A5E4?style=for-the-badge&logo=telegram&logoColor=white" alt="Join our Telegram channel">
  </a>
</p>

---

<a id="english"></a>

## English

### What is Lunex?

Lunex is a desktop launcher for **Minecraft: Java Edition**. It combines a clean
Material 3 Expressive interface with mod loader support, a built-in content
catalog, multi-account management, world backups, automatic Java selection and
signed launcher updates.

### What's in 1.5.3

- **UI fixes**: the stop button is red instead of blending with Play, the
  split-button arrow matches the Play button and disables together with it, and
  instance icons use the selected accent color.
- **First launch**: the narrator is off, the accessibility onboarding screen is
  skipped, and the game language follows the launcher (`ru_ru` / `en_us`).
- **Skins**: offline skins are re-applied to modded instances before every
  launch, and the skin editor explains that offline skins are local-only: other
  players and vanilla clients only see skins from a Microsoft account.
- **Website removed**: Lunex no longer has a GitHub Pages site.
- **Material 3 Expressive interface** with a light theme, a neutral gray-black
  dark theme, seven accent colors and a custom color picker.
- **Instances** for Fabric, Quilt, Forge and NeoForge with groups, custom icons,
  copy, rename, export and per-instance RAM, JVM and game arguments.
- **Modrinth and CurseForge catalog** with project pages, filters, dependencies,
  modpacks, update checks and conflict warnings.
- **Microsoft and offline accounts**, skin and cape management, skin presets and
  a 3D preview.
- **World backups** with restore, delete and automatic archive rotation.
- **Java and memory tools**: automatic Adoptium JRE download, recommended RAM
  calculation and JVM presets.
- **Media player** powered by the Windows system media center (SMTC): track
  info, playback controls, per-app volume and mute.
- **Discord Rich Presence** with a built-in application ID. No setup is needed;
  presence can be disabled in Settings.
- **Diagnostics**: crash analysis, log upload to mclo.gs and one-click ZIP export.
- **Signed auto-updates** with stable and beta channels.
- **Tray support**: closing the window hides Lunex to the tray instead of
  stopping it.
- **Window fix**: closing the window with X keeps it hidden in the tray, leaves
  no white window on screen and no longer reopens it, even after a WebView page
  reload; the window always fits the monitor work area.
- **Portable mode**: place a `LunexData` folder next to the executable to keep
  all data local.

### Install

1. Open the [Releases](https://github.com/floug77/Lunex/releases) page.
2. Download `Lunex_1.5.3_x64-setup.exe` or `Lunex_1.5.3_x64_en-US.msi`.
3. Run the installer and start Lunex from the desktop shortcut or the Start menu.

The portable `lunex.exe` is also available, but signed auto-updates are intended
for installed builds.

#### Verify the download

SHA-256 checksums for 1.5.3:

| File | SHA-256 |
| --- | --- |
| `Lunex_1.5.3_x64-setup.exe` | `178310873E440AC46ABE02C51B5CCF3F116C3340F8C0D18199C49AFD6C6BB879` |
| `Lunex_1.5.3_x64_en-US.msi` | `AA0E0E9DBC9C9861131A1F469D9D9A3D5EFFDF1CBB401168D799E2313152A8B9` |
| `lunex.exe` (portable) | `3514FD2ECEC064D369924586AD400D205AECA886A7BE4B76B5980A61A99E973E` |

Check a downloaded file in PowerShell:

```powershell
Get-FileHash .\Lunex_1.5.3_x64-setup.exe -Algorithm SHA256
```

VirusTotal:
[setup.exe](https://www.virustotal.com/gui/file/178310873E440AC46ABE02C51B5CCF3F116C3340F8C0D18199C49AFD6C6BB879)
·
[MSI](https://www.virustotal.com/gui/file/AA0E0E9DBC9C9861131A1F469D9D9A3D5EFFDF1CBB401168D799E2313152A8B9)

Jotti (13 engines, no detections):
[Lunex_1.5.3_x64-setup.exe](https://virusscan.jotti.org/en-US/filescanjob/pa5bfqzoa0)

The installer is not Authenticode-signed yet, so Windows SmartScreen may show a
warning. You can verify the hash, check VirusTotal, or
[build Lunex from source](https://github.com/floug77/Lunex).

### Auto-updates

- Lunex checks for updates in the background after launch when
  **Settings → Behavior → Automatically check for launcher updates** is enabled.
- You can also check manually in the launcher update card at the bottom of
  Settings.
- **Stable** receives normal releases. **Beta** receives pre-release builds.
- Every update is signed and verified before installation. If the signature does
  not match, the update is rejected.

### Build from source

Requirements:

- Node.js 20+
- Rust stable
- Tauri 2 prerequisites for Windows: WebView2 and the MSVC build tools

```powershell
npm install
npm run tauri:dev
npm run tauri:build
```

To produce signed updater artifacts, provide the private signing key and its
password through environment variables:

```powershell
$env:TAURI_SIGNING_PRIVATE_KEY = "C:\path\to\lunex.key"
$env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = "your-password"
npm run tauri:build
```

Never commit the private key or its password.

### Source code and license

- Source code: <https://github.com/floug77/Lunex>
- License: GNU General Public License v3.0 or later. See [LICENSE](LICENSE).
- Checksums and vulnerability reporting: [SECURITY.md](SECURITY.md).

### Data locations

- Settings and launcher database: `%APPDATA%\Lunex`
- Game files, Java runtimes and caches: `%LOCALAPPDATA%\Lunex`
- Portable mode: `LunexData` next to `lunex.exe`

### Disclaimer

Lunex is not affiliated with Mojang Studios or Microsoft. Minecraft is a
trademark of Mojang Studios.

---

<a id="russian"></a>

## Русский

### Что такое Lunex?

Lunex — это настольный лаунчер для **Minecraft: Java Edition**. Он объединяет
чистый интерфейс в стиле Material 3 Expressive, поддержку модлоадеров,
встроенный каталог контента, мультиаккаунт, резервные копии миров,
автоматический подбор Java и подписанные обновления лаунчера.

### Что есть в 1.5.3

- **Исправления интерфейса**: кнопка «Остановить» стала красной и больше не
  сливается с «Играть», стрелка выпадающего списка совпадает по цвету с
  «Играть» и блокируется вместе с ней, а иконка сборки использует выбранный
  акцентный цвет.
- **Первый запуск**: нарратор выключен, экран выбора нарратора не показывается,
  а язык игры берётся из языка лаунчера (`ru_ru` / `en_us`).
- **Скины**: локальный скин офлайн-аккаунта заново применяется к модифицированным
  сборкам перед каждым запуском, а редактор скина честно объясняет: другие
  игроки и ванильный клиент видят только скин аккаунта Microsoft.
- **Сайт удалён**: у Lunex больше нет сайта на GitHub Pages.
- **Интерфейс Material 3 Expressive**: светлая тема, нейтральная серо-чёрная
  тёмная тема, семь акцентных цветов и выбор собственного цвета.
- **Сборки** для Fabric, Quilt, Forge и NeoForge: группы, свои иконки,
  копирование, переименование, экспорт, отдельные RAM, JVM-аргументы и
  аргументы игры.
- **Каталог Modrinth и CurseForge**: страницы проектов, фильтры, зависимости,
  модпаки, проверка обновлений и предупреждения о конфликтах.
- **Аккаунты Microsoft и оффлайн**, управление скинами и плащами, пресеты
  скинов и 3D-предпросмотр.
- **Резервные копии миров** с восстановлением, удалением и автоматической
  ротацией архивов.
- **Java и память**: автоматическая загрузка Adoptium JRE, расчёт
  рекомендованной RAM и пресеты JVM.
- **Медиаплеер** на базе системного медиацентра Windows (SMTC): информация о
  треке, управление воспроизведением, громкость отдельного приложения и mute.
- **Discord Rich Presence** со встроенным Application ID. Настраивать ничего
  не нужно; статус можно отключить в настройках.
- **Диагностика**: анализ падений, отправка логов на mclo.gs и экспорт ZIP
  одним нажатием.
- **Подписанные автообновления** со стабильным и бета-каналом.
- **Работа в трее**: закрытие окна скрывает Lunex в трей, а не завершает его.
- **Исправление окна**: закрытие крестиком скрывает окно в трей, не оставляет
  белого окна на экране и больше не открывает его повторно даже после
  перезагрузки страницы WebView; само окно всегда помещается в рабочую область
  экрана.
- **Портативный режим**: папка `LunexData` рядом с exe хранит все данные локально.

### Установка

1. Откройте страницу [Releases](https://github.com/floug77/Lunex/releases).
2. Скачайте `Lunex_1.5.3_x64-setup.exe` или `Lunex_1.5.3_x64_en-US.msi`.
3. Запустите установщик и откройте Lunex с ярлыка на рабочем столе или из меню
   «Пуск».

Портативный `lunex.exe` тоже доступен, но подписанные автообновления
рассчитаны на установленную версию.

#### Проверка загрузки

SHA-256 для 1.5.3:

| Файл | SHA-256 |
| --- | --- |
| `Lunex_1.5.3_x64-setup.exe` | `178310873E440AC46ABE02C51B5CCF3F116C3340F8C0D18199C49AFD6C6BB879` |
| `Lunex_1.5.3_x64_en-US.msi` | `AA0E0E9DBC9C9861131A1F469D9D9A3D5EFFDF1CBB401168D799E2313152A8B9` |
| `lunex.exe` (portable) | `3514FD2ECEC064D369924586AD400D205AECA886A7BE4B76B5980A61A99E973E` |

Проверка файла в PowerShell:

```powershell
Get-FileHash .\Lunex_1.5.3_x64-setup.exe -Algorithm SHA256
```

VirusTotal:
[setup.exe](https://www.virustotal.com/gui/file/178310873E440AC46ABE02C51B5CCF3F116C3340F8C0D18199C49AFD6C6BB879)
·
[MSI](https://www.virustotal.com/gui/file/AA0E0E9DBC9C9861131A1F469D9D9A3D5EFFDF1CBB401168D799E2313152A8B9)

Jotti (13 движков, обнаружений нет):
[Lunex_1.5.3_x64-setup.exe](https://virusscan.jotti.org/en-US/filescanjob/pa5bfqzoa0)

У установщика пока нет подписи Authenticode, поэтому Windows SmartScreen может
показать предупреждение. Проверьте хеш, отчёт VirusTotal или
[соберите Lunex из исходников](https://github.com/floug77/Lunex).

### Автообновления

- Lunex проверяет обновления в фоне после запуска, если включена настройка
  **Настройки → Поведение → Автоматически проверять обновления лаунчера**.
- Проверить вручную можно в карточке обновления лаунчера внизу настроек.
- **Стабильный** канал получает обычные релизы. **Бета** — предварительные
  сборки.
- Каждое обновление подписано и проверяется перед установкой. Если подпись не
  совпадает, обновление отклоняется.

### Сборка из исходников

Требования:

- Node.js 20+
- Rust stable
- Компоненты Tauri 2 для Windows: WebView2 и MSVC build tools

```powershell
npm install
npm run tauri:dev
npm run tauri:build
```

Для подписанных updater-артефактов укажите приватный ключ и пароль через
переменные окружения:

```powershell
$env:TAURI_SIGNING_PRIVATE_KEY = "C:\path\to\lunex.key"
$env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = "your-password"
npm run tauri:build
```

Никогда не коммитьте приватный ключ и его пароль.

### Исходники и лицензия

- Исходный код: <https://github.com/floug77/Lunex>
- Лицензия: GNU General Public License v3.0 or later. См. [LICENSE](LICENSE).
- Контрольные суммы и сообщения об уязвимостях: [SECURITY.md](SECURITY.md).

### Где хранятся данные

- Настройки и база лаунчера: `%APPDATA%\Lunex`
- Файлы игры, Java и кэш: `%LOCALAPPDATA%\Lunex`
- Портативный режим: `LunexData` рядом с `lunex.exe`

### Отказ от ответственности

Lunex не связан с Mojang Studios или Microsoft. Minecraft — торговая марка
Mojang Studios.
