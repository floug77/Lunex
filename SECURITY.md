# Security policy

## Verifying downloads

Current release: **1.5.4** (Windows x64).

| File | SHA-256 |
| --- | --- |
| `Lunex_1.5.4_x64-setup.exe` | `E591B168E037321EF0716CE861C79F63353B5388780A3405639BD57C6BB2F60C` |
| `Lunex_1.5.4_x64_en-US.msi` | `C592461D7CF9289BA9925C0B339E7DB43EC0D137899584D326C2DA00FA1EB79D` |
| `lunex.exe` (portable) | `AF61A44DD3C2E0C1B8A3399B917E521FA00E0ED54F45953821B4AE54F42F8DE6` |

PowerShell:

```powershell
Get-FileHash .\Lunex_1.5.4_x64-setup.exe -Algorithm SHA256
```

VirusTotal:

- [Lunex_1.5.4_x64-setup.exe](https://www.virustotal.com/gui/file/E591B168E037321EF0716CE861C79F63353B5388780A3405639BD57C6BB2F60C)
- [Lunex_1.5.4_x64_en-US.msi](https://www.virustotal.com/gui/file/C592461D7CF9289BA9925C0B339E7DB43EC0D137899584D326C2DA00FA1EB79D)
- [lunex.exe (portable)](https://www.virustotal.com/gui/file/AF61A44DD3C2E0C1B8A3399B917E521FA00E0ED54F45953821B4AE54F42F8DE6)

Jotti (13 engines, no detections):

- [Lunex_1.5.4_x64-setup.exe](https://virusscan.jotti.org/en-US/filescanjob/ois1k0r55r)

VirusTotal pages become available after a file has been uploaded there. The
Jotti scan was run against the published 1.5.4 installer and is available now.

The installer does not have an Authenticode signature yet. Windows SmartScreen
may show a warning on first launch. The updater artifacts are signed separately
with a Minisign key and are verified by the launcher before installation.

## Lunex Skins and third-party components

- The Lunex Skins service source is in [`server/skins`](server/skins) and runs on
  Cloudflare Workers. It stores the nickname, offline UUID, skin hash and a
  SHA-256 of the publication token. The publication token itself is generated
  locally and never leaves the device.
- Uploaded skins are validated before storage: PNG signature, chunk CRC, chunk
  order, dimensions (multiple of 64×32, at most 1024×1024) and size, and
  ancillary metadata chunks are removed.
- Profile textures are signed with a dedicated RSA key; the public key is served
  in the API metadata so the client can verify it.
- [PlayerDB](https://playerdb.co) is used server-side only, to resolve
  Microsoft-account profiles for mixed servers when Mojang blocks the Worker's
  egress. Launcher account data is not sent to it.
- [authlib-injector](https://github.com/yushijinhun/authlib-injector) is
  downloaded from the official GitHub release, verified against a pinned
  SHA-256 and loaded as a Java agent without modification. It is licensed under
  AGPL-3.0 with an exception that permits use as a Java agent; Lunex does not
  bundle or relicense it.

## Honest limitation

An offline account still cannot have a globally visible skin. Only a Microsoft
account makes a skin visible to every client. Lunex Skins makes offline skins
visible to other Lunex players who launch an offline account (the launcher adds
authlib-injector automatically), including on vanilla instances. Players without
Lunex, clients without the agent and Microsoft-account players see the default
or Mojang skin.

The full source code is available at <https://github.com/floug77/Lunex> and can
be built locally:

```powershell
npm ci
npm run tauri:build
```

## Reporting a vulnerability

Please use GitHub private vulnerability reporting:

<https://github.com/floug77/Lunex/security/advisories/new>

Do not open a public issue for security problems.

---

# Политика безопасности

## Проверка загрузок

Актуальный релиз: **1.5.4** (Windows x64).

| Файл | SHA-256 |
| --- | --- |
| `Lunex_1.5.4_x64-setup.exe` | `E591B168E037321EF0716CE861C79F63353B5388780A3405639BD57C6BB2F60C` |
| `Lunex_1.5.4_x64_en-US.msi` | `C592461D7CF9289BA9925C0B339E7DB43EC0D137899584D326C2DA00FA1EB79D` |
| `lunex.exe` (portable) | `AF61A44DD3C2E0C1B8A3399B917E521FA00E0ED54F45953821B4AE54F42F8DE6` |

PowerShell:

```powershell
Get-FileHash .\Lunex_1.5.4_x64-setup.exe -Algorithm SHA256
```

VirusTotal:

- [Lunex_1.5.4_x64-setup.exe](https://www.virustotal.com/gui/file/E591B168E037321EF0716CE861C79F63353B5388780A3405639BD57C6BB2F60C)
- [Lunex_1.5.4_x64_en-US.msi](https://www.virustotal.com/gui/file/C592461D7CF9289BA9925C0B339E7DB43EC0D137899584D326C2DA00FA1EB79D)
- [lunex.exe (portable)](https://www.virustotal.com/gui/file/AF61A44DD3C2E0C1B8A3399B917E521FA00E0ED54F45953821B4AE54F42F8DE6)

Jotti (13 движков, обнаружений нет):

- [Lunex_1.5.4_x64-setup.exe](https://virusscan.jotti.org/en-US/filescanjob/ois1k0r55r)

Страницы VirusTotal становятся доступны после загрузки файла на VirusTotal.
Сканирование Jotti выполнено для опубликованного установщика 1.5.4 и доступно
сейчас.

У установщика пока нет подписи Authenticode, поэтому Windows SmartScreen может
показать предупреждение при первом запуске. Артефакты автообновления подписаны
отдельным ключом Minisign и проверяются лаунчером перед установкой.

## Lunex Skins и сторонние компоненты

- Исходники сервиса Lunex Skins лежат в [`server/skins`](server/skins), он
  работает на Cloudflare Workers. Сервис хранит ник, офлайн-UUID, хеш скина и
  SHA-256 токена публикации. Сам токен создаётся локально и не покидает
  устройство.
- Загруженные скины проверяются до сохранения: сигнатура PNG, CRC каждого
  чанка, порядок чанков, размеры (кратны 64×32, не больше 1024×1024) и вес;
  служебные чанки метаданных удаляются.
- Текстуры профилей подписываются отдельным ключом RSA; публичный ключ отдаётся
  в метаданных API, поэтому клиент может проверить подпись.
- [PlayerDB](https://playerdb.co) используется только на сервере, чтобы
  разрешать профили аккаунтов Microsoft для смешанных серверов, когда Mojang
  блокирует исходящие запросы воркера. Данные аккаунтов лаунчера туда не
  отправляются.
- [authlib-injector](https://github.com/yushijinhun/authlib-injector)
  скачивается из официального GitHub-релиза, проверяется по закреплённому
  SHA-256 и подключается как Java-агент без изменений. Он распространяется под
  AGPL-3.0 с исключением, разрешающим использование в качестве Java-агента;
  Lunex не включает его в сборку и не меняет лицензию.

## Честное ограничение

Офлайн-аккаунт по-прежнему не может иметь глобально видимый скин. Глобально
скин виден всем только у аккаунта Microsoft. Lunex Skins делает офлайн-скины
видимыми другим игрокам Lunex, которые запускают игру с офлайн-аккаунта (лаунчер
сам подключает authlib-injector), включая ванильные сборки. Игроки без Lunex,
клиенты без агента и игроки с аккаунтом Microsoft видят стандартный или
Mojang-скин.

Полный исходный код доступен на <https://github.com/floug77/Lunex> и собирается
локально:

```powershell
npm ci
npm run tauri:build
```

## Сообщение об уязвимости

Используйте приватный отчёт GitHub:

<https://github.com/floug77/Lunex/security/advisories/new>

Не создавайте публичный issue для проблем безопасности.
