# Lunex Skins

Минимальный Yggdrasil-совместимый сервис скинов для Lunex. Работает на
Cloudflare Workers + KV, бесплатного тарифа достаточно для небольшого лаунчера.

A minimal Yggdrasil-compatible skin service for Lunex. It runs on Cloudflare
Workers + KV; the free tier is enough for a small launcher.

## Что умеет / Endpoints

- `GET /` — метаданные для `authlib-injector` (включая `skinDomains` и публичный ключ).
- `GET /sessionserver/session/minecraft/profile/:uuid` — профиль с подписанным
  свойством `textures`. Если UUID не опубликован в Lunex Skins, сервис отдаёт
  профиль аккаунта Microsoft, чтобы на смешанных серверах были видны обычные скины.
- `POST /api/profiles/minecraft` — пакетный поиск профилей по нику (Minecraft
  name → UUID).
- `GET /textures/:hash` — PNG-текстура.
- `GET /skins/:name.json` — источник `CustomSkinAPI` для `CustomSkinLoader`.
- `POST /api/skin` — публикация офлайн-скина.
- `DELETE /api/skin` — снятие опубликованного скина (нужен тот же токен).
- `GET /health` — проверка живости.

Скин привязан к офлайн-UUID (`UUID.nameUUIDFromBytes("OfflinePlayer:" + ник)`),
поэтому его видят другие игроки Lunex, которые запускают игру с офлайн-аккаунта,
на любом сервере, принимающем офлайн-аккаунты, включая ванильные сборки — при
условии, что у них подключён `authlib-injector` (Lunex добавляет его
автоматически для офлайн-аккаунтов).

## Ограничения / Limitations

- Игроки без Lunex, клиенты без `authlib-injector` и игроки с аккаунтом
  Microsoft видят стандартный или Mojang-скин. Глобально скин виден всем только
  у аккаунта Microsoft.
- Первая публикация ника закрепляет его за токеном установки. Обновлять и
  удалять скин может только то устройство Lunex, где он был опубликован
  впервые; другое устройство получит `409`.
- Workers KV: 100 000 чтений и 1 000 записей в день на бесплатном тарифе.
  Текстуры кешируются через Cache API.
- Сервис не является системой аккаунтов: он не выдаёт токены Minecraft и не
  заменяет вход Microsoft.

## Скины аккаунтов Microsoft / Microsoft-account skins

`sessionserver.mojang.com` отвечает Cloudflare Workers кодом `403`, поэтому
прямой прокси из воркера невозможен. Как fallback используется PlayerDB: он
возвращает то же самое свойство `textures`, подписанное ключом Mojang. Сервис
пропускает его только если `profileId` совпадает с запрошенным UUID, все URL
ведут на `textures.minecraft.net` и подпись присутствует. Клиент всё равно
проверяет подпись ключом Mojang, поэтому подделка невозможна.

## Развёртывание / Deployment

```bash
cd server/skins
npm install
npx wrangler login
npx wrangler kv namespace create SKINS
# скопировать id в wrangler.toml
npm run keygen > lunex-skins-key.json 2> public-key.pem
# public-key.pem уже вставлен в wrangler.toml; при ротации обновите его
npx wrangler secret put SIGNING_KEY < lunex-skins-key.json
npx wrangler deploy
```

После деплоя проверьте:

```bash
curl https://<worker>.workers.dev/health
curl https://<worker>.workers.dev/
```

URL воркера указывается в лаунчере в настройках (`skinServiceUrl`) или в
константе `DEFAULT_SKIN_SERVICE` в `src-tauri/src/skins_service.rs`.

## Локальная разработка / Local development

```bash
cd server/skins
npm install
cp .dev.vars.example .dev.vars   # вставьте приватный ключ
npx wrangler dev
```

Для локального KV достаточно `wrangler dev` — он поднимает эмуляцию.

## Безопасность / Security

- Приватный ключ подписи хранится только в секрете `SIGNING_KEY`.
- Загруженный PNG проверяется по сигнатуре, CRC каждого чанка, размеру и
  кратности 64×32; служебные чанки (`tEXt`, `eXIf` и т.п.) удаляются, чтобы
  нельзя было пронести посторонние данные.
- Токен публикации хранится на сервере только как SHA-256.
- Сервис не является системой аккаунтов: он не выдаёт токены Minecraft и не
  заменяет вход Microsoft.
