# Security policy

## Verifying downloads

Current release: **1.5.2** (Windows x64).

| File | SHA-256 |
| --- | --- |
| `Lunex_1.5.2_x64-setup.exe` | `C10659B082FB179BC73648FEF76AB10B1066FC84EFC55DECEC80583C943943B1` |
| `Lunex_1.5.2_x64_en-US.msi` | `AB64C89F6E497BD365F34EEBE5706585515F11C1E18682E9B73B72913302E021` |
| `lunex.exe` (portable) | `7CAC26FF880D8C7BBBD1804423E1225DFF53E24477747A36C8A178FCE7590D04` |

PowerShell:

```powershell
Get-FileHash .\Lunex_1.5.2_x64-setup.exe -Algorithm SHA256
```

VirusTotal:

- [Lunex_1.5.2_x64-setup.exe](https://www.virustotal.com/gui/file/C10659B082FB179BC73648FEF76AB10B1066FC84EFC55DECEC80583C943943B1)
- [Lunex_1.5.2_x64_en-US.msi](https://www.virustotal.com/gui/file/AB64C89F6E497BD365F34EEBE5706585515F11C1E18682E9B73B72913302E021)
- [lunex.exe (portable)](https://www.virustotal.com/gui/file/7CAC26FF880D8C7BBBD1804423E1225DFF53E24477747A36C8A178FCE7590D04)

Jotti (13 engines, no detections):

- [Lunex_1.5.2_x64-setup.exe](https://virusscan.jotti.org/en-US/filescanjob/qu6x0h63ok)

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
| `Lunex_1.5.2_x64-setup.exe` | `C10659B082FB179BC73648FEF76AB10B1066FC84EFC55DECEC80583C943943B1` |
| `Lunex_1.5.2_x64_en-US.msi` | `AB64C89F6E497BD365F34EEBE5706585515F11C1E18682E9B73B72913302E021` |
| `lunex.exe` (portable) | `7CAC26FF880D8C7BBBD1804423E1225DFF53E24477747A36C8A178FCE7590D04` |

PowerShell:

```powershell
Get-FileHash .\Lunex_1.5.2_x64-setup.exe -Algorithm SHA256
```

VirusTotal:

- [Lunex_1.5.2_x64-setup.exe](https://www.virustotal.com/gui/file/C10659B082FB179BC73648FEF76AB10B1066FC84EFC55DECEC80583C943943B1)
- [Lunex_1.5.2_x64_en-US.msi](https://www.virustotal.com/gui/file/AB64C89F6E497BD365F34EEBE5706585515F11C1E18682E9B73B72913302E021)
- [lunex.exe (portable)](https://www.virustotal.com/gui/file/7CAC26FF880D8C7BBBD1804423E1225DFF53E24477747A36C8A178FCE7590D04)

Jotti (13 движков, обнаружений нет):

- [Lunex_1.5.2_x64-setup.exe](https://virusscan.jotti.org/en-US/filescanjob/qu6x0h63ok)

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
