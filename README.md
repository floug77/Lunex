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
  <img src="https://img.shields.io/badge/version-1.6.0-2ea043?style=flat-square" alt="Version 1.6.0">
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

- **Lunex sign-in is required**: the launcher asks you to sign in to Lunex before
  it starts. Register a nickname with a password (email optional); the nickname
  is reserved for its owner. Anonymous offline accounts from older versions are
  removed once on first launch.
- **Email confirmation and password reset**: the email is optional, but once set
  it can be confirmed and used to reset the password from the sign-in screen.
  Confirmation links live for 24 hours, reset links for 1 hour, and both are
  stored on the server only as SHA-256 hashes.
- **Skins for everyone**: look up a skin by licensed nickname, upload your own
  PNG, browse the public gallery of published skins, or apply any gallery skin
  to an account.
- **Offline skins visible to other Lunex players**: a linked Lunex account
  publishes the offline skin, and the launcher adds
  [authlib-injector](https://github.com/yushijinhun/authlib-injector) to the JVM,
  so other Lunex players on offline accounts see the skin on any server that
  accepts offline accounts, including vanilla instances. The agent is downloaded
  once and verified by SHA-256.
- **Nickname changes**: change the nickname from the account menu; the published
  skin and the offline UUID move with it.
- **CustomSkinLoader**: modded instances still get a `Lunex` `CustomSkinAPI`
  source, so skins work even when the Java agent cannot be injected.
- **Microsoft skins keep working**: profiles that were not published in Lunex
  Skins are resolved to the normal Mojang-signed texture, so mixed servers show
  Microsoft-account skins too.
- **Settings toggle**: **Show my skin to other Lunex players** publishes or
  removes all linked offline skins at once. Removing an offline account also
  removes its published skin.
- **Honest limitation**: players without Lunex, clients without the agent and
  Microsoft-account players still see the default or Mojang skin. Only a
  Microsoft account makes a skin globally visible.
- **Skin upload checks**: the service validates the PNG signature, every chunk
  CRC, dimensions and size, and strips ancillary metadata chunks.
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
  capes, alongside the Lunex account; skin presets and a 3D preview are included.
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
2. Download `Lunex_1.6.0_x64-setup.exe` or `Lunex_1.6.0_x64_en-US.msi`.
3. Run the installer and start Lunex from the desktop shortcut or the Start menu.

The portable `lunex.exe` is also available, but signed auto-updates are intended
for installed builds.

#### Verify the download

SHA-256 checksums for 1.6.0:

| File | SHA-256 |
| --- | --- |
| `Lunex_1.6.0_x64-setup.exe` | `120558A273843D0B49B29A4308FB4179997EE72C66339E5BB09431746B7F20F3` |
| `Lunex_1.6.0_x64_en-US.msi` | `4EC9F4D44A995AB6C618F99145EE256C1E0BD647808A9B350C045E81EC43C50A` |
| `lunex.exe` (portable) | `75DABFD8072E330DF85FB6CEFD85AC686CE458D0FEB89FEC165BCFC472521876` |

Check a downloaded file in PowerShell:

```powershell
Get-FileHash .\Lunex_1.6.0_x64-setup.exe -Algorithm SHA256
```

VirusTotal (pages appear after the files are uploaded):
[setup.exe](https://www.virustotal.com/gui/file/120558A273843D0B49B29A4308FB4179997EE72C66339E5BB09431746B7F20F3)
·
[MSI](https://www.virustotal.com/gui/file/4EC9F4D44A995AB6C618F99145EE256C1E0BD647808A9B350C045E81EC43C50A)
·
[portable](https://www.virustotal.com/gui/file/75DABFD8072E330DF85FB6CEFD85AC686CE458D0FEB89FEC165BCFC472521876)

Third-party scans for 1.6.0 will be linked here after the files are uploaded.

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

### Lunex Skins and third-party data

- The skin service source is in [`server/skins`](server/skins) and runs on
  Cloudflare Workers. Cloudflare D1 stores accounts (nickname, PBKDF2 password
  hash, optional email), hashed session tokens and the public gallery; Workers KV
  stores the signed profile and the PNG texture.
- [PlayerDB](https://playerdb.co) is used only server-side to resolve
  Microsoft-account profiles for mixed servers. Launcher account data is never
  sent to it.
- Confirmation and password-reset emails are delivered through
  [Resend](https://resend.com) when the Worker has `RESEND_API_KEY` and
  `MAIL_FROM` configured. Addresses stay in D1; verification and reset tokens are
  stored only as SHA-256 hashes.
- [authlib-injector](https://github.com/yushijinhun/authlib-injector) is
  downloaded from its official GitHub release, verified by SHA-256 and loaded as
  a Java agent. It is not modified.
- Skin publication can be disabled in Settings; turning the toggle off, signing
  out of Lunex or deleting an offline account removes its published skin.

### Data locations

- Settings: `%APPDATA%\Lunex`
- Launcher database (`lunex.db`), game files, Java runtimes and caches:
  `%LOCALAPPDATA%\Lunex`
- Server lists: `%LOCALAPPDATA%\Lunex\instances\<instance>\minecraft\servers.dat`
- Local skins, Lunex session tokens (the launcher session is
  `skins\lunex\launcher.json`) and the skin agent:
  `%LOCALAPPDATA%\Lunex\skins` and `%LOCALAPPDATA%\Lunex\runtime`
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

- **Вход в Lunex обязателен**: перед запуском лаунчер просит войти в аккаунт
  Lunex. Зарегистрируйте ник с паролем (почта необязательна) — ник закрепляется
  за владельцем. Анонимные офлайн-аккаунты старых версий удаляются один раз при
  первом запуске.
- **Подтверждение почты и сброс пароля**: почта необязательна, но если она
  указана, её можно подтвердить и использовать для сброса пароля прямо с экрана
  входа. Ссылка подтверждения живёт 24 часа, сброса — 1 час, а на сервере обе
  хранятся только как SHA-256.
- **Скины для всех**: поиск скина по нику лицензионного игрока, загрузка своего
  PNG, публичная галерея опубликованных скинов и применение любого скина из
  галереи к аккаунту.
- **Офлайн-скины видны другим игрокам Lunex**: привязанный аккаунт Lunex
  публикует офлайн-скин, а лаунчер добавляет
  [authlib-injector](https://github.com/yushijinhun/authlib-injector)
  в JVM для офлайн-аккаунтов, поэтому другие игроки Lunex с офлайн-аккаунтом
  видят скин на любом сервере, который принимает офлайн-аккаунты, включая
  ванильные сборки. Агент скачивается один раз и проверяется по SHA-256.
- **Смена ника**: ник можно сменить в меню аккаунта; опубликованный скин и
  офлайн-UUID переезжают вместе с ним.
- **CustomSkinLoader**: модифицированные сборки по-прежнему получают источник
  `Lunex` (`CustomSkinAPI`), так что скин работает, даже если Java-агент не
  удалось подключить.
- **Скины Microsoft не ломаются**: профили, которых нет в Lunex Skins,
  разрешаются в обычную текстуру, подписанную Mojang, поэтому на смешанных
  серверах видны и скины аккаунтов Microsoft.
- **Переключатель в настройках**: **Показывать мой скин другим игрокам Lunex**
  публикует или снимает все привязанные офлайн-скины сразу. Удаление
  офлайн-аккаунта также убирает его скин из сервиса.
- **Честное ограничение**: игроки без Lunex, клиенты без агента и игроки с
  аккаунтом Microsoft видят стандартный или Mojang-скин. Глобально скин виден
  всем только у аккаунта Microsoft.
- **Проверка загрузки скина**: сервис проверяет сигнатуру PNG, CRC каждого
  чанка, размеры и вес, а служебные чанки метаданных удаляет.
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
  скинов и плащей Mojang — вместе с аккаунтом Lunex; есть пресеты скинов и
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
2. Скачайте `Lunex_1.6.0_x64-setup.exe` или `Lunex_1.6.0_x64_en-US.msi`.
3. Запустите установщик и откройте Lunex с ярлыка на рабочем столе или из меню
   «Пуск».

Портативный `lunex.exe` тоже доступен, но подписанные автообновления
рассчитаны на установленную версию.

#### Проверка загрузки

SHA-256 для 1.6.0:

| Файл | SHA-256 |
| --- | --- |
| `Lunex_1.6.0_x64-setup.exe` | `120558A273843D0B49B29A4308FB4179997EE72C66339E5BB09431746B7F20F3` |
| `Lunex_1.6.0_x64_en-US.msi` | `4EC9F4D44A995AB6C618F99145EE256C1E0BD647808A9B350C045E81EC43C50A` |
| `lunex.exe` (portable) | `75DABFD8072E330DF85FB6CEFD85AC686CE458D0FEB89FEC165BCFC472521876` |

Проверка файла в PowerShell:

```powershell
Get-FileHash .\Lunex_1.6.0_x64-setup.exe -Algorithm SHA256
```

VirusTotal (страницы появятся после загрузки файлов):
[setup.exe](https://www.virustotal.com/gui/file/120558A273843D0B49B29A4308FB4179997EE72C66339E5BB09431746B7F20F3)
·
[MSI](https://www.virustotal.com/gui/file/4EC9F4D44A995AB6C618F99145EE256C1E0BD647808A9B350C045E81EC43C50A)
·
[portable](https://www.virustotal.com/gui/file/75DABFD8072E330DF85FB6CEFD85AC686CE458D0FEB89FEC165BCFC472521876)

Сторонние отчёты для 1.6.0 появятся здесь после загрузки файлов.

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

### Lunex Skins и сторонние данные

- Исходники сервиса скинов лежат в [`server/skins`](server/skins), он работает
  на Cloudflare Workers. Cloudflare D1 хранит аккаунты (ник, PBKDF2-хеш пароля,
  необязательную почту), хеши токенов сессий и публичную галерею; Workers KV
  хранит подписанный профиль и PNG-текстуру.
- [PlayerDB](https://playerdb.co) используется только на сервере, чтобы
  разрешать профили аккаунтов Microsoft для смешанных серверов. Данные
  аккаунтов лаунчера туда не отправляются.
- Письма подтверждения и сброса пароля отправляются через
  [Resend](https://resend.com), если у воркера заданы `RESEND_API_KEY` и
  `MAIL_FROM`. Адреса хранятся в D1, а токены подтверждения и сброса — только в
  виде SHA-256.
- [authlib-injector](https://github.com/yushijinhun/authlib-injector)
  скачивается из официального GitHub-релиза, проверяется по SHA-256 и
  подключается как Java-агент. Он не изменяется.
- Публикацию скинов можно отключить в настройках; выключение переключателя,
  выход из Lunex или удаление офлайн-аккаунта убирает опубликованный скин.
- Лаунчер сам подбирает рабочий адрес сервиса: сначала основной (`skinServiceUrl`
  или адрес по умолчанию), затем тот же хост на портах Cloudflare 2053, 2083,
  2087, 2096 и 8443. Это помогает в сетях, где закрыт 443. Если не отвечает ни
  один адрес, вход завершается ошибкой `service_unreachable` за несколько секунд,
  а не после долгого таймаута.

### Где хранятся данные

- Настройки: `%APPDATA%\Lunex`
- База лаунчера (`lunex.db`), файлы игры, Java и кэш:
  `%LOCALAPPDATA%\Lunex`
- Списки серверов: `%LOCALAPPDATA%\Lunex\instances\<сборка>\minecraft\servers.dat`
- Локальные скины, токены сессий Lunex (сессия лаунчера —
  `skins\lunex\launcher.json`) и агент скинов:
  `%LOCALAPPDATA%\Lunex\skins` и `%LOCALAPPDATA%\Lunex\runtime`
- Портативный режим: `LunexData` рядом с `lunex.exe`

### Отказ от ответственности

Lunex не связан с Mojang Studios или Microsoft. Minecraft — торговая марка
Mojang Studios.
