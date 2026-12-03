# Security policy

## Verifying downloads

Current release: **1.5.2** (Windows x64).

| File | SHA-256 |
| --- | --- |
| `Lunex_1.5.2_x64-setup.exe` | `64908D601C791F6472EC4B07AAC66A3E9E6DBBB921CB3B85406EEC91AE2852F0` |
| `Lunex_1.5.2_x64_en-US.msi` | `8B7043F57A66BB356F5536B6C05A425D0612FF9D9CB89E268FA690BD613C9A09` |
| `lunex.exe` (portable) | `DC431C0A34533A85D2D1B7C7AEA294AED61D0D629CF43E24448633ED128376FF` |

PowerShell:

```powershell
Get-FileHash .\Lunex_1.5.2_x64-setup.exe -Algorithm SHA256
```

VirusTotal:

- [Lunex_1.5.2_x64-setup.exe](https://www.virustotal.com/gui/file/64908D601C791F6472EC4B07AAC66A3E9E6DBBB921CB3B85406EEC91AE2852F0)
- [Lunex_1.5.2_x64_en-US.msi](https://www.virustotal.com/gui/file/8B7043F57A66BB356F5536B6C05A425D0612FF9D9CB89E268FA690BD613C9A09)
- [lunex.exe (portable)](https://www.virustotal.com/gui/file/DC431C0A34533A85D2D1B7C7AEA294AED61D0D629CF43E24448633ED128376FF)

Jotti (13 engines, no detections):

- [Lunex_1.5.2_x64-setup.exe](https://virusscan.jotti.org/en-US/filescanjob/qltmesjqwq)

VirusTotal pages become available after a file has been uploaded there. The
Jotti scan was run against the published 1.5.2 installer and is available now.

The installer does not have an Authenticode signature yet. Windows SmartScreen
may show a warning on first launch. The updater artifacts are signed separately
with a Minisign key and are verified by the launcher before installation.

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

Актуальный релиз: **1.5.2** (Windows x64).

| Файл | SHA-256 |
| --- | --- |
| `Lunex_1.5.2_x64-setup.exe` | `64908D601C791F6472EC4B07AAC66A3E9E6DBBB921CB3B85406EEC91AE2852F0` |
| `Lunex_1.5.2_x64_en-US.msi` | `8B7043F57A66BB356F5536B6C05A425D0612FF9D9CB89E268FA690BD613C9A09` |
| `lunex.exe` (portable) | `DC431C0A34533A85D2D1B7C7AEA294AED61D0D629CF43E24448633ED128376FF` |

PowerShell:

```powershell
Get-FileHash .\Lunex_1.5.2_x64-setup.exe -Algorithm SHA256
```

VirusTotal:

- [Lunex_1.5.2_x64-setup.exe](https://www.virustotal.com/gui/file/64908D601C791F6472EC4B07AAC66A3E9E6DBBB921CB3B85406EEC91AE2852F0)
- [Lunex_1.5.2_x64_en-US.msi](https://www.virustotal.com/gui/file/8B7043F57A66BB356F5536B6C05A425D0612FF9D9CB89E268FA690BD613C9A09)
- [lunex.exe (portable)](https://www.virustotal.com/gui/file/DC431C0A34533A85D2D1B7C7AEA294AED61D0D629CF43E24448633ED128376FF)

Jotti (13 движков, обнаружений нет):

- [Lunex_1.5.2_x64-setup.exe](https://virusscan.jotti.org/en-US/filescanjob/qltmesjqwq)

Страницы VirusTotal становятся доступны после загрузки файла на VirusTotal.
Сканирование Jotti выполнено для опубликованного установщика 1.5.2 и доступно
сейчас.

У установщика пока нет подписи Authenticode, поэтому Windows SmartScreen может
показать предупреждение при первом запуске. Артефакты автообновления подписаны
отдельным ключом Minisign и проверяются лаунчером перед установкой.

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
