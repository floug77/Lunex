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
  <img src="https://img.shields.io/badge/version-1.5.7-2ea043?style=flat-square" alt="Version 1.5.7">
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

### What's new

- **Version-aware mod migration**: copy or move selected mods between instances
  with the same mod loader (Fabric, Quilt, Forge or NeoForge), with select-all in
  the dialog. Move mode removes source files only after a successful transfer.
  If the target uses another Minecraft version, Lunex picks and downloads the
  compatible Modrinth or CurseForge version automatically instead of copying an
  incompatible jar, and missing required dependencies can be installed into the
  target. `.disabled` files keep their state, existing files are reported as
  conflicts unless replacement is enabled, and mods without a compatible version
  are listed with the reason instead of being copied.
- **Mod backups and rollback**: view and manage automatic and manual mod backups
  per instance, restore a previous set of mods, and rely on automatic safety
  backups created before deleting, updating, installing, transferring or
  restoring mods.
- **Skins work in-game reliably**: publishing an offline skin now succeeds even
  for nicknames with leftover Lunex account records, and the skin service
  falls back across Cloudflare HTTPS ports, so CustomSkinLoader and
  authlib-injector receive the published skin.
- **Offline accounts**: create a nickname with one click — no registration,
  email or password. Accounts are stored on this device and switch instantly.
  Microsoft accounts remain available for online-mode servers.
- **Local skins**: look up a skin by licensed nickname or upload your own PNG and
  apply it to every instance. Modded instances receive
  [CustomSkinLoader](https://modrinth.com/mod/customskinloader) automatically,
  so the skin is visible there.
- **Honest limitation**: vanilla clients and other players do not see a local
  offline skin. Only a Microsoft account makes a skin globally visible.
- **Microsoft skins keep working**: Microsoft-account profiles resolve to the
  normal Mojang-signed texture, so mixed servers show those skins too.
- **No account lock-in**: a Lunex sign-in is no longer required. Profiles linked
  to Lunex in older versions keep working as offline accounts, and their skins
  stay local.
- **UI fixes**: the stop button is red instead of blending with Play, the
  split-button arrow matches the Play button and disables together with it, and
  instance icons use the selected accent color.
- **First launch**: the narrator is off, the accessibility onboarding screen is
  skipped, and the game language follows the launcher (`ru_ru` / `en_us`).
- **Material 3 Expressive interface** with a light theme, a neutral gray-black
  dark theme, seven accent colors and a custom color picker.
- **Instances** for Fabric, Quilt, Forge and NeoForge with groups, custom icons,
  copy, rename, export and per-instance RAM, JVM and game arguments.
- **Modrinth and CurseForge catalog** with project pages, filters, dependencies,
  modpacks, update checks and conflict warnings.
- **Microsoft accounts stay supported** for online-mode servers, Mojang skins and
  capes, alongside offline accounts; skin presets and a 3D preview are included.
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
2. Download the latest Lunex installer.
3. Run the installer and start Lunex from the desktop shortcut or the Start menu.

The portable `lunex.exe` is also available, but signed auto-updates are intended
for installed builds.

The installer is not Authenticode-signed yet, so Windows SmartScreen may show a
warning. You can verify the download hash published with the release or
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

### Skins and third-party data

- Skins are stored locally under `%LOCALAPPDATA%\Lunex\skins` and never leave
  this device.
- [CustomSkinLoader](https://modrinth.com/mod/customskinloader) is downloaded
  from Modrinth into modded instances so they can read the local skin.
- Microsoft skin and cape data is requested directly from the Mojang API with the
  account's own token. Launcher credentials are never sent to third parties.
- The Lunex Skins service source remains in [`server/skins`](server/skins) for
  reference, but this build does not contact it: sign-in, skin publishing and the
  skin agent are disabled.

### Data locations

- Settings: `%APPDATA%\Lunex`
- Launcher database (`lunex.db`), game files, Java runtimes and caches:
  `%LOCALAPPDATA%\Lunex`
- Server lists: `%LOCALAPPDATA%\Lunex\instances\<instance>\minecraft\servers.dat`
- Local skins and cached runtime data: `%LOCALAPPDATA%\Lunex\skins` and
  `%LOCALAPPDATA%\Lunex\runtime`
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

### Что нового

- **Перенос модов с подбором версий**: выбранные моды можно перенести между
  сборками с одинаковым загрузчиком (Fabric, Quilt, Forge или NeoForge). Если
  версия Minecraft в целевой сборке отличается, лаунчер сам подбирает и
  скачивает совместимую версию из Modrinth или CurseForge вместо копирования
  неподходящего jar. Файлы `.disabled` сохраняют состояние, совпадающие файлы
  показываются как конфликты без включённой замены, а моды без совместимой
  версии перечисляются с причиной и не копируются.
- **Скины надёжно работают в игре**: публикация офлайн-скина теперь проходит
  даже для ников со старыми записями аккаунтов Lunex, а сервис скинов
  переключается между HTTPS-портами Cloudflare, поэтому CustomSkinLoader и
  authlib-injector получают опубликованный скин.
- **Оффлайн-аккаунты**: ник создаётся одним нажатием — без регистрации, почты
  и пароля. Аккаунты хранятся на этом устройстве и переключаются мгновенно.
  Аккаунты Microsoft по-прежнему доступны для серверов с online-mode.
- **Локальные скины**: скин можно найти по нику лицензионного игрока или
  загрузить свой PNG и применить ко всем сборкам. В модифицированные сборки
  лаунчер сам устанавливает
  [CustomSkinLoader](https://modrinth.com/mod/customskinloader), поэтому скин
  виден там.
- **Честное ограничение**: ванильные клиенты и другие игроки не видят локальный
  офлайн-скин. Глобально скин виден всем только у аккаунта Microsoft.
- **Скины Microsoft не ломаются**: профили аккаунтов Microsoft разрешаются в
  обычную текстуру, подписанную Mojang, поэтому на смешанных серверах видны и
  эти скины.
- **Без привязки к аккаунту**: вход в Lunex больше не требуется. Профили,
  привязанные к Lunex в старых версиях, продолжают работать как офлайн-аккаунты,
  а их скины остаются локальными.
- **Исправления интерфейса**: кнопка «Остановить» стала красной и больше не
  сливается с «Играть», стрелка выпадающего списка совпадает по цвету с
  «Играть» и блокируется вместе с ней, а иконка сборки использует выбранный
  акцентный цвет.
- **Первый запуск**: нарратор выключен, экран выбора нарратора не показывается,
  а язык игры берётся из языка лаунчера (`ru_ru` / `en_us`).
- **Интерфейс Material 3 Expressive**: светлая тема, нейтральная серо-чёрная
  тёмная тема, семь акцентных цветов и выбор собственного цвета.
- **Сборки** для Fabric, Quilt, Forge и NeoForge: группы, свои иконки,
  копирование, переименование, экспорт, отдельные RAM, JVM-аргументы и
  аргументы игры.
- **Каталог Modrinth и CurseForge**: страницы проектов, фильтры, зависимости,
  модпаки, проверка обновлений и предупреждения о конфликтах.
- **Аккаунты Microsoft остаются поддержанными** для серверов с online-mode,
  скинов и плащей Mojang — вместе с офлайн-аккаунтами; есть пресеты скинов и
  3D-предпросмотр.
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
2. Скачайте последний установщик Lunex.
3. Запустите установщик и откройте Lunex с ярлыка на рабочем столе или из меню
   «Пуск».

Портативный `lunex.exe` тоже доступен, но подписанные автообновления
рассчитаны на установленную версию.

У установщика пока нет подписи Authenticode, поэтому Windows SmartScreen может
показать предупреждение. Сверьте хеш, опубликованный вместе с релизом, или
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

### Скины и сторонние данные

- Скины хранятся локально в `%LOCALAPPDATA%\Lunex\skins` и не покидают это
  устройство.
- [CustomSkinLoader](https://modrinth.com/mod/customskinloader) скачивается с
  Modrinth в модифицированные сборки, чтобы они могли читать локальный скин.
- Данные скинов и плащей Microsoft запрашиваются напрямую у Mojang API с токеном
  самого аккаунта. Учётные данные лаунчера третьим сторонам не передаются.
- Исходники сервиса Lunex Skins остаются в [`server/skins`](server/skins) для
  справки, но эта сборка к нему не обращается: вход, публикация скинов и агент
  скинов отключены.

### Где хранятся данные

- Настройки: `%APPDATA%\Lunex`
- База лаунчера (`lunex.db`), файлы игры, Java и кэш:
  `%LOCALAPPDATA%\Lunex`
- Списки серверов: `%LOCALAPPDATA%\Lunex\instances\<сборка>\minecraft\servers.dat`
- Локальные скины и кэш среды выполнения: `%LOCALAPPDATA%\Lunex\skins` и
  `%LOCALAPPDATA%\Lunex\runtime`
- Портативный режим: `LunexData` рядом с `lunex.exe`

### Отказ от ответственности

Lunex не связан с Mojang Studios или Microsoft. Minecraft — торговая марка
Mojang Studios.
