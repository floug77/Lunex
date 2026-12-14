# Lunex Skins

Минимальный Yggdrasil-совместимый сервис скинов для Lunex. Работает на
Cloudflare Workers: KV хранит текстуры и подписанные профили, D1 — аккаунты,
сессии и галерею. Бесплатного тарифа достаточно для небольшого лаунчера.

A minimal Yggdrasil-compatible skin service for Lunex. It runs on Cloudflare
Workers: KV stores textures and signed profiles, D1 stores accounts, sessions and
the gallery. The free tier is enough for a small launcher.

## Что умеет / Endpoints

- `GET /` — метаданные для `authlib-injector` (включая `skinDomains` и публичный ключ).
- `GET /sessionserver/session/minecraft/profile/:uuid` — профиль с подписанным
  свойством `textures`. Если UUID не опубликован в Lunex Skins, сервис отдаёт
  профиль аккаунта Microsoft, чтобы на смешанных серверах были видны обычные скины.
- `POST /api/profiles/minecraft` — пакетный поиск профилей по нику (Minecraft
  name → UUID).
- `GET /textures/:hash` — PNG-текстура.
- `GET /skins/:name.json` — источник `CustomSkinAPI` для `CustomSkinLoader`.
- `GET /api/gallery` — публичная галерея опубликованных скинов (курсорная пагинация).
- `GET /api/account/check?name=` — зарегистрирован ли ник.
- `POST /api/account/register` — регистрация: ник, пароль, необязательная почта.
- `POST /api/account/login` — вход, возвращает токен сессии.
- `GET /api/account` — текущий аккаунт и его скин (Bearer-токен).
- `PATCH /api/account` — смена ника или почты (Bearer-токен).
- `DELETE /api/account` — удаление аккаунта и скина, нужен пароль (Bearer-токен).
- `POST /api/account/logout` — отзыв текущей сессии.
- `POST /api/account/email/verify` — подтверждение почты по токену из письма.
- `POST /api/account/email/resend` — повторное письмо подтверждения (Bearer-токен).
- `POST /api/account/password/forgot` — запрос сброса пароля по подтверждённой почте.
- `POST /api/account/password/reset` — установка нового пароля по токену.
- `GET /verify-email?token=` — страница подтверждения почты.
- `GET` и `POST /reset-password?token=` — страница и обработка нового пароля.
- `POST /api/skin` — публикация скина (Bearer-токен).
- `DELETE /api/skin` — снятие опубликованного скина (Bearer-токен).
- `POST /api/skin/offline` — публикация скина офлайн-ника без регистрации.
- `DELETE /api/skin/offline?name=` — снятие скина офлайн-ника.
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
- Зарегистрированный ник закрепляется за аккаунтом Lunex. Офлайн-аккаунт может
  использовать его только после входа в этот аккаунт; публикация и удаление
  скина требуют действующей сессии.
- Workers KV: 100 000 чтений и 1 000 записей в день на бесплатном тарифе.
  Текстуры кешируются через Cache API.
- Сервис не выдаёт токены Minecraft и не заменяет вход Microsoft: это
  собственные аккаунты Lunex для ников и скинов.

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
npx wrangler d1 create lunex-skins
# скопировать id KV и D1 в wrangler.toml
npx wrangler d1 migrations apply lunex-skins --remote
npm run keygen > lunex-skins-key.json 2> public-key.pem
# public-key.pem уже вставлен в wrangler.toml; при ротации обновите его
npx wrangler secret put SIGNING_KEY < lunex-skins-key.json
# письма подтверждения и сброса пароля (необязательно, но нужно для сброса)
npx wrangler secret put RESEND_API_KEY
# MAIL_FROM — подтверждённый отправитель в Resend, например "Lunex <no-reply@lunex.example>"
# SITE_URL — публичный адрес сервиса для ссылок в письмах; по умолчанию берётся из запроса
npx wrangler deploy
```

Почта необязательна при регистрации, но сброс пароля работает только для
подтверждённого адреса. Без `RESEND_API_KEY` и `MAIL_FROM` регистрация и вход
продолжают работать, а попытка отправить письмо возвращает `503`.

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

Для локального KV и D1 достаточно `wrangler dev`; схему D1 применяйте командой
`npx wrangler d1 migrations apply lunex-skins --local`.

## Безопасность / Security

- Приватный ключ подписи хранится только в секрете `SIGNING_KEY`.
- Загруженный PNG проверяется по сигнатуре, CRC каждого чанка, размеру и
  кратности 64×32; служебные чанки (`tEXt`, `eXIf` и т.п.) удаляются, чтобы
  нельзя было пронести посторонние данные.
- Пароли хранятся как PBKDF2-HMAC-SHA256 со случайной солью и 100 000 итераций.
  Токены сессий хранятся только как SHA-256 и живут 30 дней.
- Вход, регистрация и удаление аккаунта ограничены по частоте; для удаления
  нужен пароль.
- Токены подтверждения почты и сброса пароля хранятся только как SHA-256 и живут
  24 часа и 1 час соответственно. После сброса пароля все сессии аккаунта
  отзываются.
- Сервис не выдаёт токены Minecraft и не заменяет вход Microsoft.
