# Security policy

## Verifying downloads

Current release: **1.5.3** (Windows x64).

| File | SHA-256 |
| --- | --- |
| `Lunex_1.5.3_x64-setup.exe` | `178310873E440AC46ABE02C51B5CCF3F116C3340F8C0D18199C49AFD6C6BB879` |
| `Lunex_1.5.3_x64_en-US.msi` | `AA0E0E9DBC9C9861131A1F469D9D9A3D5EFFDF1CBB401168D799E2313152A8B9` |
| `lunex.exe` (portable) | `3514FD2ECEC064D369924586AD400D205AECA886A7BE4B76B5980A61A99E973E` |

PowerShell:

```powershell
Get-FileHash .\Lunex_1.5.3_x64-setup.exe -Algorithm SHA256
```

VirusTotal:

- [Lunex_1.5.3_x64-setup.exe](https://www.virustotal.com/gui/file/178310873E440AC46ABE02C51B5CCF3F116C3340F8C0D18199C49AFD6C6BB879)
- [Lunex_1.5.3_x64_en-US.msi](https://www.virustotal.com/gui/file/AA0E0E9DBC9C9861131A1F469D9D9A3D5EFFDF1CBB401168D799E2313152A8B9)
- [lunex.exe (portable)](https://www.virustotal.com/gui/file/3514FD2ECEC064D369924586AD400D205AECA886A7BE4B76B5980A61A99E973E)

Jotti (13 engines, no detections):

- [Lunex_1.5.3_x64-setup.exe](https://virusscan.jotti.org/en-US/filescanjob/pa5bfqzoa0)

VirusTotal pages become available after a file has been uploaded there. The
Jotti scan was run against the published 1.5.3 installer and is available now.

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

Актуальный релиз: **1.5.3** (Windows x64).

| Файл | SHA-256 |
| --- | --- |
| `Lunex_1.5.3_x64-setup.exe` | `178310873E440AC46ABE02C51B5CCF3F116C3340F8C0D18199C49AFD6C6BB879` |
| `Lunex_1.5.3_x64_en-US.msi` | `AA0E0E9DBC9C9861131A1F469D9D9A3D5EFFDF1CBB401168D799E2313152A8B9` |
| `lunex.exe` (portable) | `3514FD2ECEC064D369924586AD400D205AECA886A7BE4B76B5980A61A99E973E` |

PowerShell:

```powershell
Get-FileHash .\Lunex_1.5.3_x64-setup.exe -Algorithm SHA256
```

VirusTotal:

- [Lunex_1.5.3_x64-setup.exe](https://www.virustotal.com/gui/file/178310873E440AC46ABE02C51B5CCF3F116C3340F8C0D18199C49AFD6C6BB879)
- [Lunex_1.5.3_x64_en-US.msi](https://www.virustotal.com/gui/file/AA0E0E9DBC9C9861131A1F469D9D9A3D5EFFDF1CBB401168D799E2313152A8B9)
- [lunex.exe (portable)](https://www.virustotal.com/gui/file/3514FD2ECEC064D369924586AD400D205AECA886A7BE4B76B5980A61A99E973E)

Jotti (13 движков, обнаружений нет):

- [Lunex_1.5.3_x64-setup.exe](https://virusscan.jotti.org/en-US/filescanjob/pa5bfqzoa0)

Страницы VirusTotal становятся доступны после загрузки файла на VirusTotal.
Сканирование Jotti выполнено для опубликованного установщика 1.5.3 и доступно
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
