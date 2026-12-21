/**
 * Lunex Skins — minimal Yggdrasil-compatible skin service.
 *
 * Endpoints:
 *   GET  /                                            API metadata for authlib-injector
 *   GET  /sessionserver/session/minecraft/profile/:id Profile + signed textures property
 *   POST /api/profiles/minecraft                      Batch profile lookup by name
 *   GET  /textures/:hash                              PNG texture
 *   GET  /skins/:name.json                            CustomSkinLoader (CustomSkinAPI) source
 *   GET  /api/gallery                                 Public gallery of published skins
 *   GET  /api/account/check?name=                     Is a nickname registered?
 *   POST /api/account/register                        Create an account (nickname + password)
 *   POST /api/account/login                           Log in
 *   GET  /api/account                                 Current account and skin
 *   PATCH /api/account                                Change nickname or email
 *   DELETE /api/account                               Delete the account and its skin
 *   POST /api/account/logout                          Revoke the current session
 *   POST /api/account/email/verify                    Confirm an email token
 *   POST /api/account/email/resend                    Send a new confirmation token
 *   POST /api/account/password/forgot                 Start password reset by email
 *   POST /api/account/password/reset                  Complete password reset
 *   GET  /verify-email?token=                         Email confirmation page
 *   GET  /reset-password?token=                       Password reset page
 *   POST /api/skin                                    Publish a skin (Bearer session)
 *   DELETE /api/skin                                  Remove a published skin (Bearer session)
 *   POST /api/skin/offline                            Publish an offline nickname's skin
 *   DELETE /api/skin/offline?name=                    Remove an offline nickname's skin
 *   GET  /health                                      Liveness probe
 *
 * Profiles that are not published in Lunex Skins are resolved through Mojang
 * (with a PlayerDB fallback, because Mojang blocks Workers egress), so
 * Microsoft-account players keep their normal skins on mixed servers.
 *
 * Storage: Workers KV (binding SKINS) for textures and profiles, D1 (binding DB)
 * for accounts, sessions and the public gallery.
 * Secrets: SIGNING_KEY = {"n":"...","e":"AQAB","d":"..."} (base64url, RSA private key)
 *          RESEND_API_KEY = Resend API key (email confirmation and reset)
 * Vars:    PUBLIC_KEY_PEM = PEM-encoded RSA public key
 *          MAIL_FROM = verified sender, for example "Lunex <no-reply@lunex.example>"
 *          SITE_URL = public origin used in email links (optional, defaults to request origin)
 */

const MAX_SKIN_BYTES = 128 * 1024;
const MAX_SKIN_DIMENSION = 1024;
const NAME_RE = /^[A-Za-z0-9_]{3,16}$/;
const PASSWORD_MIN = 8;
const PASSWORD_MAX = 128;
const SESSION_TTL_MS = 30 * 24 * 60 * 60 * 1000;
const VERIFY_TTL_MS = 24 * 60 * 60 * 1000;
const RESET_TTL_MS = 60 * 60 * 1000;
const PBKDF2_ITERATIONS = 100_000;
const GALLERY_PAGE = 24;

const CORS = {
  "Access-Control-Allow-Origin": "*",
  "Access-Control-Allow-Methods": "GET, POST, PATCH, DELETE, OPTIONS",
  "Access-Control-Allow-Headers": "Content-Type, Authorization",
  "Access-Control-Max-Age": "86400",
};

export default {
  async fetch(request, env) {
    try {
      if (request.method === "OPTIONS") {
        return new Response(null, { status: 204, headers: CORS });
      }
      return await route(request, env);
    } catch (error) {
      if (error instanceof HttpError) {
        return json(
          { error: error.error, errorMessage: error.message },
          error.status,
        );
      }
      const message = error instanceof Error ? error.message : String(error);
      return json({ error: "internal_error", errorMessage: message }, 500);
    }
  },
};

async function route(request, env) {
  const url = new URL(request.url);
  const path = url.pathname.replace(/\/+$/, "") || "/";

  if (request.method === "GET" && path === "/") {
    return json(
      {
        meta: {
          serverName: "Lunex Skins",
          implementationName: "Lunex Skins",
          implementationVersion: "1.0.0",
          "feature.no_mojang_namespace": true,
          "feature.legacy_skin_api": false,
          "feature.username_check": false,
          "feature.enable_profile_key": false,
          "feature.enable_mojang_anti_features": false,
        },
        skinDomains: [url.hostname],
        signaturePublickey: env.PUBLIC_KEY_PEM,
      },
      200,
      { "Cache-Control": "public, max-age=300" },
    );
  }

  if (request.method === "GET" && path === "/health") {
    return json({ ok: true });
  }

  const profileMatch = path.match(
    /^\/sessionserver\/session\/minecraft\/profile\/([0-9a-fA-F-]{32,36})$/,
  );
  if (request.method === "GET" && profileMatch) {
    return profile(request, env, profileMatch[1]);
  }

  const textureMatch = path.match(/^\/textures\/([0-9a-f]{64})$/);
  if (request.method === "GET" && textureMatch) {
    return texture(request, env, textureMatch[1]);
  }

  const cslMatch = path.match(/^\/skins\/([A-Za-z0-9_]{3,16})\.json$/);
  if (request.method === "GET" && cslMatch) {
    return cslSkin(request, env, cslMatch[1]);
  }

  if (request.method === "POST" && path === "/api/profiles/minecraft") {
    return profileLookup(request, env);
  }

  if (request.method === "GET" && path === "/api/account/check") {
    return accountCheck(request, env);
  }

  if (request.method === "POST" && path === "/api/account/register") {
    return accountRegister(request, env);
  }

  if (request.method === "POST" && path === "/api/account/login") {
    return accountLogin(request, env);
  }

  if (request.method === "POST" && path === "/api/account/logout") {
    return accountLogout(request, env);
  }

  if (request.method === "POST" && path === "/api/account/email/verify") {
    return accountEmailVerify(request, env);
  }

  if (request.method === "POST" && path === "/api/account/email/resend") {
    return accountEmailResend(request, env);
  }

  if (request.method === "POST" && path === "/api/account/password/forgot") {
    return accountPasswordForgot(request, env);
  }

  if (request.method === "POST" && path === "/api/account/password/reset") {
    return accountPasswordReset(request, env);
  }

  if (request.method === "GET" && path === "/verify-email") {
    return emailVerifyPage(request, env);
  }

  if (request.method === "GET" && path === "/reset-password") {
    return resetPasswordPage(request, env);
  }

  if (request.method === "POST" && path === "/reset-password") {
    return resetPasswordSubmit(request, env);
  }

  if (request.method === "GET" && path === "/api/account") {
    return accountInfo(request, env);
  }

  if (request.method === "PATCH" && path === "/api/account") {
    return accountUpdate(request, env);
  }

  if (request.method === "DELETE" && path === "/api/account") {
    return accountDelete(request, env);
  }

  if (request.method === "GET" && path === "/api/gallery") {
    return gallery(request, env);
  }

  if (request.method === "POST" && path === "/api/skin") {
    return upload(request, env);
  }

  if (request.method === "DELETE" && path === "/api/skin") {
    return unpublish(request, env);
  }

  if (request.method === "POST" && path === "/api/skin/offline") {
    return uploadOffline(request, env);
  }

  if (request.method === "DELETE" && path === "/api/skin/offline") {
    return unpublishOffline(request, env);
  }

  return json({ error: "not_found", errorMessage: "Unknown endpoint" }, 404);
}

function cacheKey(origin, path) {
  return new Request(`${origin}${path}`, { method: "GET" });
}

function profileCacheKey(origin, uuid) {
  const compact = uuid.replace(/-/g, "").toLowerCase();
  return cacheKey(origin, `/sessionserver/session/minecraft/profile/${compact}`);
}

function cslCacheKey(origin, name) {
  return cacheKey(origin, `/skins/${name.toLowerCase()}.json`);
}

/**
 * Drops cached profile and CustomSkinLoader responses for a nickname, so a
 * freshly published or removed skin is visible right away instead of after
 * the 30-60 second edge cache expires.
 */
async function purgeSkinCache(request, name) {
  const origin = new URL(request.url).origin;
  const uuid = offlineUuid(name);
  const dashed = `${uuid.slice(0, 8)}-${uuid.slice(8, 12)}-${uuid.slice(12, 16)}-${uuid.slice(16, 20)}-${uuid.slice(20)}`;
  const cache = caches.default;
  await Promise.all([
    cache.delete(profileCacheKey(origin, uuid)),
    cache.delete(profileCacheKey(origin, dashed)),
    cache.delete(cslCacheKey(origin, name)),
  ]);
}

async function profile(request, env, rawUuid) {
  const cache = caches.default;
  const origin = new URL(request.url).origin;
  const key = profileCacheKey(origin, rawUuid);
  const cached = await cache.match(key);
  if (cached) return cached;

  const uuid = rawUuid.replace(/-/g, "").toLowerCase();
  const raw = await env.SKINS.get(`profile:${uuid}`);
  if (!raw) {
    return proxyMojangProfile(request, uuid);
  }
  const record = JSON.parse(raw);
  const textures = {
    timestamp: Date.now(),
    profileId: uuid,
    profileName: record.name,
    textures: {
      SKIN: {
        url: `${origin}/textures/${record.hash}`,
        metadata: { model: record.model === "slim" ? "slim" : "default" },
      },
    },
  };
  const value = bytesToBase64(
    new TextEncoder().encode(JSON.stringify(textures)),
  );
  const signature = await signValue(value, env);
  const response = json(
    {
      id: uuid,
      name: record.name,
      properties: [{ name: "textures", value, signature }],
    },
    200,
    { "Cache-Control": "public, max-age=30" },
  );
  await cache.put(key, response.clone());
  return response;
}

/**
 * Returns a profile for a UUID that was never published in Lunex Skins (for
 * example a Microsoft-account player).
 *
 * The official session server is tried first. Mojang currently answers
 * Cloudflare Workers egress with HTTP 403, so a cached copy of the very same
 * Mojang-signed `textures` property is requested from PlayerDB instead. The
 * property is only passed through when it is signed for this UUID and every
 * texture URL points at Mojang's official texture host.
 */
async function proxyMojangProfile(request, uuid) {
  const search = new URL(request.url).search;
  const direct = await fetchJson(
    `https://sessionserver.mojang.com/session/minecraft/profile/${uuid}${search}`,
  );
  if (direct && typeof direct.id === "string") {
    return json(direct, 200, { "Cache-Control": "public, max-age=30" });
  }

  const row = await fetchJson(`https://playerdb.co/api/player/minecraft/${uuid}`);
  const player = row?.data?.player;
  if (!player) return noContent();
  const id = String(player.raw_id || player.id || "")
    .replace(/-/g, "")
    .toLowerCase();
  if (id !== uuid) return noContent();

  const properties = [];
  for (const property of Array.isArray(player.properties)
    ? player.properties
    : []) {
    if (property?.name !== "textures") continue;
    if (!isMojangTextures(property.value, uuid)) continue;
    if (typeof property.signature !== "string" || property.signature === "") {
      continue;
    }
    properties.push({
      name: "textures",
      value: property.value,
      signature: property.signature,
    });
  }
  if (properties.length === 0) return noContent();
  return json(
    { id: uuid, name: player.username, properties },
    200,
    { "Cache-Control": "public, max-age=30" },
  );
}

function noContent() {
  return new Response(null, { status: 204, headers: CORS });
}

const MOJANG_TEXTURE_HOSTS = new Set(["textures.minecraft.net"]);

/** True when a textures property belongs to `uuid` and uses Mojang's CDN. */
function isMojangTextures(value, uuid) {
  if (typeof value !== "string") return false;
  let decoded;
  try {
    decoded = JSON.parse(base64ToUtf8(value));
  } catch {
    return false;
  }
  const profileId = String(decoded?.profileId || "")
    .replace(/-/g, "")
    .toLowerCase();
  if (profileId !== uuid) return false;
  const textures = decoded?.textures;
  if (!textures || typeof textures !== "object") return false;
  const entries = [textures.SKIN, textures.CAPE].filter(Boolean);
  if (entries.length === 0) return false;
  return entries.every((entry) => {
    if (typeof entry.url !== "string") return false;
    try {
      return MOJANG_TEXTURE_HOSTS.has(new URL(entry.url).hostname);
    } catch {
      return false;
    }
  });
}

function base64ToUtf8(value) {
  const binary = atob(value.replace(/\s+/g, ""));
  const bytes = new Uint8Array(binary.length);
  for (let index = 0; index < binary.length; index += 1) {
    bytes[index] = binary.charCodeAt(index);
  }
  return new TextDecoder().decode(bytes);
}

/** Fetches JSON with a hard timeout. Returns null on any failure. */
async function fetchJson(url, init = {}, timeoutMs = 5000) {
  try {
    const response = await fetch(url, {
      ...init,
      headers: { Accept: "application/json", ...(init.headers || {}) },
      signal: AbortSignal.timeout(timeoutMs),
    });
    if (!response.ok) return null;
    return await response.json();
  } catch {
    return null;
  }
}

/**
 * Batch lookup used by Minecraft for name -> UUID resolution. Published Lunex
 * nicknames come from KV; everything else is resolved through Mojang, with a
 * PlayerDB fallback for the same egress restriction as profile lookups.
 */
async function profileLookup(request, env) {
  let names;
  try {
    names = await request.json();
  } catch {
    return json({ error: "bad_request", errorMessage: "Malformed JSON" }, 400);
  }
  if (!Array.isArray(names)) {
    return json(
      { error: "bad_request", errorMessage: "Expected an array of names" },
      400,
    );
  }
  const requested = names
    .filter((name) => typeof name === "string" && NAME_RE.test(name))
    .slice(0, 10);
  const found = [];
  const missing = [];
  for (const name of requested) {
    const uuid = await env.SKINS.get(`name:${name.toLowerCase()}`);
    if (uuid) {
      found.push({ id: uuid, name });
    } else {
      missing.push(name);
    }
  }
  if (missing.length > 0) {
    const rows = await fetchJson("https://api.mojang.com/profiles/minecraft", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(missing),
    });
    if (Array.isArray(rows)) {
      for (const row of rows) {
        if (row && typeof row.id === "string" && typeof row.name === "string") {
          found.push({ id: row.id, name: row.name });
        }
      }
    }
    for (const name of missing) {
      if (found.some((entry) => entry.name.toLowerCase() === name.toLowerCase())) {
        continue;
      }
      const row = await fetchJson(
        `https://playerdb.co/api/player/minecraft/${encodeURIComponent(name)}`,
      );
      const player = row?.data?.player;
      if (!player) continue;
      const id = String(player.raw_id || player.id || "").replace(/-/g, "");
      if (!/^[0-9a-f]{32}$/i.test(id)) continue;
      found.push({ id: id.toLowerCase(), name: player.username || name });
    }
  }
  return json(found, 200, { "Cache-Control": "public, max-age=60" });
}

async function texture(request, env, hash) {
  const cache = caches.default;
  const cached = await cache.match(request);
  if (cached) return cached;

  const data = await env.SKINS.get(`texture:${hash}`, "arrayBuffer");
  if (!data) {
    return new Response("Not found", { status: 404, headers: CORS });
  }
  const response = new Response(data, {
    headers: {
      ...CORS,
      "Content-Type": "image/png",
      "Cache-Control": "public, max-age=31536000, immutable",
    },
  });
  await cache.put(request, response.clone());
  return response;
}

async function cslSkin(request, env, name) {
  const cache = caches.default;
  const origin = new URL(request.url).origin;
  const key = cslCacheKey(origin, name);
  const cached = await cache.match(key);
  if (cached) return cached;

  const uuid = await env.SKINS.get(`name:${name.toLowerCase()}`);
  if (!uuid) {
    return json({ error: "not_found", errorMessage: "Skin not found" }, 404);
  }
  const raw = await env.SKINS.get(`profile:${uuid}`);
  if (!raw) {
    return json({ error: "not_found", errorMessage: "Skin not found" }, 404);
  }
  const record = JSON.parse(raw);
  const response = json(
    {
      skin: `${origin}/textures/${record.hash}`,
      model: record.model === "slim" ? "slim" : "default",
    },
    200,
    { "Cache-Control": "public, max-age=60" },
  );
  await cache.put(key, response.clone());
  return response;
}

/* -------------------------------- Accounts -------------------------------- */

class HttpError extends Error {
  constructor(status, error, message) {
    super(message);
    this.status = status;
    this.error = error;
  }
}

function clientIp(request) {
  return request.headers.get("cf-connecting-ip") || "local";
}

function bearerToken(request) {
  const header = request.headers.get("authorization") || "";
  const match = header.match(/^Bearer\s+([A-Za-z0-9_-]{16,256})$/i);
  return match ? match[1] : null;
}

function bytesToBase64Url(bytes) {
  return bytesToBase64(bytes)
    .replace(/\+/g, "-")
    .replace(/\//g, "_")
    .replace(/=+$/g, "");
}

function randomToken() {
  return bytesToBase64Url(crypto.getRandomValues(new Uint8Array(32)));
}

function cleanName(value) {
  const name = typeof value === "string" ? value.trim() : "";
  if (!NAME_RE.test(name)) {
    throw new HttpError(
      400,
      "invalid_name",
      "Ник: 3–16 символов, латиница, цифры и подчёркивание.",
    );
  }
  return name;
}

function cleanPassword(value) {
  const password = typeof value === "string" ? value : "";
  if (password.length < PASSWORD_MIN || password.length > PASSWORD_MAX) {
    throw new HttpError(
      400,
      "invalid_password",
      `Пароль должен содержать от ${PASSWORD_MIN} до ${PASSWORD_MAX} символов.`,
    );
  }
  return password;
}

function cleanEmail(value) {
  if (value === undefined || value === null || value === "") return null;
  const email = String(value).trim();
  if (
    email.length > 254 ||
    !/^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(email)
  ) {
    throw new HttpError(
      400,
      "invalid_email",
      "Укажите корректный адрес почты или оставьте поле пустым.",
    );
  }
  return email;
}

async function jsonBody(request) {
  const contentType = request.headers.get("content-type") || "";
  if (!contentType.includes("application/json")) {
    throw new HttpError(415, "bad_request", "Expected application/json");
  }
  const contentLength = Number(request.headers.get("content-length") || "0");
  if (contentLength > 512 * 1024) {
    throw new HttpError(413, "payload_too_large", "Запрос слишком большой.");
  }
  try {
    return await request.json();
  } catch {
    throw new HttpError(400, "bad_request", "Malformed JSON");
  }
}

async function derivePassword(password, salt, iterations) {
  const key = await crypto.subtle.importKey(
    "raw",
    new TextEncoder().encode(password),
    "PBKDF2",
    false,
    ["deriveBits"],
  );
  const bits = await crypto.subtle.deriveBits(
    { name: "PBKDF2", hash: "SHA-256", salt, iterations },
    key,
    256,
  );
  return new Uint8Array(bits);
}

async function hashPassword(password) {
  const salt = crypto.getRandomValues(new Uint8Array(16));
  const hash = await derivePassword(password, salt, PBKDF2_ITERATIONS);
  return `pbkdf2$${PBKDF2_ITERATIONS}$${bytesToBase64(salt)}$${bytesToBase64(hash)}`;
}

function timingSafeEqual(left, right) {
  if (left.length !== right.length) return false;
  let difference = 0;
  for (let index = 0; index < left.length; index += 1) {
    difference |= left[index] ^ right[index];
  }
  return difference === 0;
}

async function verifyPassword(password, stored) {
  const parts = String(stored).split("$");
  if (parts.length !== 4 || parts[0] !== "pbkdf2") return false;
  const iterations = Number(parts[1]);
  if (!Number.isInteger(iterations) || iterations < 1000) return false;
  let salt;
  let expected;
  try {
    salt = base64ToBytes(parts[2]);
    expected = base64ToBytes(parts[3]);
  } catch {
    return false;
  }
  const actual = await derivePassword(password, salt, iterations);
  return timingSafeEqual(actual, expected);
}

async function allowAttempt(env, key, limit, windowMs) {
  const now = Date.now();
  const resetAt = now + windowMs;
  const row = await env.DB.prepare(
    `INSERT INTO rate_limits (key, count, reset_at) VALUES (?1, 1, ?2)
     ON CONFLICT(key) DO UPDATE SET
       count = CASE WHEN reset_at <= ?3 THEN 1 ELSE count + 1 END,
       reset_at = CASE WHEN reset_at <= ?3 THEN ?2 ELSE reset_at END
     RETURNING count`,
  )
    .bind(key, resetAt, now)
    .first();
  return Number(row?.count || 0) <= limit;
}

async function createSession(env, accountId) {
  const token = randomToken();
  const tokenHash = await sha256Hex(new TextEncoder().encode(token));
  const now = Date.now();
  await env.DB.batch([
    env.DB.prepare(
      `INSERT INTO sessions (token_hash, account_id, created_at, expires_at)
       VALUES (?1, ?2, ?3, ?4)`,
    ).bind(tokenHash, accountId, now, now + SESSION_TTL_MS),
    env.DB.prepare("DELETE FROM sessions WHERE expires_at < ?1").bind(now),
  ]);
  return token;
}

async function requireAuth(request, env) {
  const token = bearerToken(request);
  if (!token) {
    throw new HttpError(
      401,
      "account_required",
      "Войдите в аккаунт Lunex, чтобы управлять скином.",
    );
  }
  const tokenHash = await sha256Hex(new TextEncoder().encode(token));
  const row = await env.DB.prepare(
    `SELECT a.id, a.name, a.name_key, a.password_hash, a.email,
            a.email_verified, a.created_at, a.updated_at, s.expires_at
     FROM sessions s JOIN accounts a ON a.id = s.account_id
     WHERE s.token_hash = ?1`,
  )
    .bind(tokenHash)
    .first();
  if (!row) {
    throw new HttpError(
      401,
      "session_invalid",
      "Сессия истекла. Войдите в аккаунт Lunex заново.",
    );
  }
  if (Number(row.expires_at) <= Date.now()) {
    await env.DB.prepare("DELETE FROM sessions WHERE token_hash = ?1")
      .bind(tokenHash)
      .run();
    throw new HttpError(
      401,
      "session_expired",
      "Сессия истекла. Войдите в аккаунт Lunex заново.",
    );
  }
  return { account: row, tokenHash };
}

function publicAccount(row) {
  return {
    id: row.id,
    name: row.name,
    uuid: offlineUuid(row.name),
    email: row.email || null,
    emailVerified: Number(row.email_verified || 0) === 1,
    createdAt: Number(row.created_at),
    updatedAt: Number(row.updated_at),
  };
}

async function accountSkin(env, accountId, origin) {
  const row = await env.DB.prepare(
    "SELECT hash, model, updated_at FROM skins WHERE account_id = ?1 AND hidden = 0",
  )
    .bind(accountId)
    .first();
  if (!row) return null;
  return {
    hash: row.hash,
    model: row.model === "slim" ? "slim" : "default",
    updatedAt: Number(row.updated_at),
    textureUrl: `${origin}/textures/${row.hash}`,
  };
}

async function accountCheck(request, env) {
  const url = new URL(request.url);
  const name = cleanName(url.searchParams.get("name") || "");
  const row = await env.DB.prepare(
    "SELECT 1 AS found FROM accounts WHERE name_key = ?1",
  )
    .bind(name.toLowerCase())
    .first();
  return json(
    { name, registered: !!row },
    200,
    { "Cache-Control": "public, max-age=10" },
  );
}

async function accountRegister(request, env) {
  const body = await jsonBody(request);
  const name = cleanName(body.name);
  const password = cleanPassword(body.password);
  const email = cleanEmail(body.email);
  const ip = clientIp(request);
  if (!(await allowAttempt(env, `register:${ip}`, 10, 60 * 60 * 1000))) {
    throw new HttpError(
      429,
      "rate_limited",
      "Слишком много попыток регистрации. Попробуйте позже.",
    );
  }

  const id = crypto.randomUUID();
  const nameKey = name.toLowerCase();
  const passwordHash = await hashPassword(password);
  const now = Date.now();
  try {
    await env.DB.prepare(
      `INSERT INTO accounts (id, name, name_key, password_hash, email, created_at, updated_at)
       VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)`,
    )
      .bind(id, name, nameKey, passwordHash, email, now, now)
      .run();
  } catch (error) {
    if (String(error).includes("UNIQUE")) {
      throw new HttpError(
        409,
        "nickname_taken",
        "Этот ник уже зарегистрирован. Войдите в аккаунт Lunex.",
      );
    }
    throw error;
  }

  let verificationSent = false;
  if (email) {
    verificationSent = await sendVerificationEmail(request, env, {
      id,
      name,
      email,
    });
  }

  const token = await createSession(env, id);
  return json({
    ok: true,
    token,
    emailVerificationSent: verificationSent,
    account: publicAccount({
      id,
      name,
      name_key: nameKey,
      email,
      email_verified: 0,
      created_at: now,
      updated_at: now,
    }),
  });
}

async function accountLogin(request, env) {
  const body = await jsonBody(request);
  const name = cleanName(body.name);
  const password = cleanPassword(body.password);
  const nameKey = name.toLowerCase();
  const ip = clientIp(request);
  const allowed =
    (await allowAttempt(env, `login:${ip}:${nameKey}`, 10, 15 * 60 * 1000)) &&
    (await allowAttempt(env, `login-name:${nameKey}`, 30, 15 * 60 * 1000));
  if (!allowed) {
    throw new HttpError(
      429,
      "rate_limited",
      "Слишком много попыток входа. Попробуйте через 15 минут.",
    );
  }

  const row = await env.DB.prepare(
    `SELECT id, name, name_key, password_hash, email, email_verified,
            created_at, updated_at
     FROM accounts WHERE name_key = ?1`,
  )
    .bind(nameKey)
    .first();
  if (!row || !(await verifyPassword(password, row.password_hash))) {
    throw new HttpError(
      401,
      "invalid_credentials",
      "Неверный ник или пароль.",
    );
  }

  const token = await createSession(env, row.id);
  return json({ ok: true, token, account: publicAccount(row) });
}

async function accountLogout(request, env) {
  const auth = await requireAuth(request, env);
  await env.DB.prepare("DELETE FROM sessions WHERE token_hash = ?1")
    .bind(auth.tokenHash)
    .run();
  return json({ ok: true });
}

async function accountInfo(request, env) {
  const auth = await requireAuth(request, env);
  const origin = new URL(request.url).origin;
  return json({
    ok: true,
    account: publicAccount(auth.account),
    skin: await accountSkin(env, auth.account.id, origin),
  });
}

async function accountUpdate(request, env) {
  const auth = await requireAuth(request, env);
  const body = await jsonBody(request);
  const oldName = auth.account.name;
  const oldKey = auth.account.name_key;
  const name = body.name === undefined ? oldName : cleanName(body.name);
  const nameKey = name.toLowerCase();
  const email =
    body.email === undefined ? auth.account.email : cleanEmail(body.email);
  const emailChanged =
    String(email || "").toLowerCase() !==
    String(auth.account.email || "").toLowerCase();
  const emailVerified = emailChanged
    ? 0
    : Number(auth.account.email_verified || 0);

  if (nameKey !== oldKey) {
    const taken = await env.DB.prepare(
      "SELECT id FROM accounts WHERE name_key = ?1 AND id <> ?2",
    )
      .bind(nameKey, auth.account.id)
      .first();
    if (taken) {
      throw new HttpError(
        409,
        "nickname_taken",
        "Этот ник уже зарегистрирован. Выберите другой.",
      );
    }
  }

  const now = Date.now();
  try {
    await env.DB.prepare(
      `UPDATE accounts
       SET name = ?1, name_key = ?2, email = ?3, email_verified = ?4,
           updated_at = ?5
       WHERE id = ?6`,
    )
      .bind(name, nameKey, email, emailVerified, now, auth.account.id)
      .run();
  } catch (error) {
    if (String(error).includes("UNIQUE")) {
      throw new HttpError(
        409,
        "nickname_taken",
        "Этот ник уже зарегистрирован. Выберите другой.",
      );
    }
    throw error;
  }

  if (nameKey !== oldKey) {
    const oldUuid = offlineUuid(oldName);
    const newUuid = offlineUuid(name);
    const raw = await env.SKINS.get(`profile:${oldUuid}`);
    if (raw) {
      const record = JSON.parse(raw);
      record.name = name;
      await env.SKINS.put(`profile:${newUuid}`, JSON.stringify(record));
      await env.SKINS.delete(`profile:${oldUuid}`);
      await env.SKINS.put(`name:${nameKey}`, newUuid);
    }
    const mapped = await env.SKINS.get(`name:${oldKey}`);
    if (mapped === oldUuid) {
      await env.SKINS.delete(`name:${oldKey}`);
    }
    await purgeSkinCache(request, oldName);
    await purgeSkinCache(request, name);
  }

  let verificationSent = false;
  if (emailChanged) {
    // Old links must not be able to confirm or reset the new address.
    await env.DB.prepare(
      `UPDATE accounts
       SET verify_token_hash = NULL, verify_expires = NULL,
           reset_token_hash = NULL, reset_expires = NULL
       WHERE id = ?1`,
    )
      .bind(auth.account.id)
      .run();
  }
  if (emailChanged && email) {
    verificationSent = await sendVerificationEmail(request, env, {
      id: auth.account.id,
      name,
      email,
    });
  }

  const updated = {
    ...auth.account,
    name,
    name_key: nameKey,
    email,
    email_verified: emailVerified,
    updated_at: now,
  };
  return json({
    ok: true,
    account: publicAccount(updated),
    emailVerificationSent: verificationSent,
  });
}

async function accountDelete(request, env) {
  const auth = await requireAuth(request, env);
  const body = await jsonBody(request);
  const password = cleanPassword(body.password);
  if (!(await verifyPassword(password, auth.account.password_hash))) {
    throw new HttpError(401, "invalid_credentials", "Неверный пароль.");
  }

  const uuid = offlineUuid(auth.account.name);
  const skin = await env.DB.prepare(
    "SELECT hash FROM skins WHERE account_id = ?1",
  )
    .bind(auth.account.id)
    .first();
  await env.DB.prepare("DELETE FROM skins WHERE account_id = ?1")
    .bind(auth.account.id)
    .run();
  await env.DB.prepare("DELETE FROM sessions WHERE account_id = ?1")
    .bind(auth.account.id)
    .run();
  await env.DB.prepare("DELETE FROM accounts WHERE id = ?1")
    .bind(auth.account.id)
    .run();
  await env.SKINS.delete(`profile:${uuid}`);
  const mapped = await env.SKINS.get(`name:${auth.account.name_key}`);
  if (mapped === uuid) {
    await env.SKINS.delete(`name:${auth.account.name_key}`);
  }
  if (skin) {
    const other = await env.DB.prepare(
      "SELECT 1 AS used FROM skins WHERE hash = ?1 LIMIT 1",
    )
      .bind(skin.hash)
      .first();
    if (!other) {
      await env.SKINS.delete(`texture:${skin.hash}`);
    }
  }
  await purgeSkinCache(request, auth.account.name);
  return json({ ok: true });
}

function siteOrigin(request, env) {
  const configured = String(env.SITE_URL || "").trim();
  return (configured || new URL(request.url).origin).replace(/\/+$/, "");
}

function escapeHtml(value) {
  return String(value)
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;")
    .replace(/'/g, "&#39;");
}

async function sendMail(env, { to, subject, html, text }) {
  if (!env.RESEND_API_KEY || !env.MAIL_FROM) {
    throw new HttpError(
      503,
      "email_unavailable",
      "Почтовый сервис не настроен. Обратитесь к администратору Lunex.",
    );
  }
  const response = await fetch("https://api.resend.com/emails", {
    method: "POST",
    headers: {
      Authorization: `Bearer ${env.RESEND_API_KEY}`,
      "Content-Type": "application/json",
    },
    body: JSON.stringify({
      from: env.MAIL_FROM,
      to: [to],
      subject,
      html,
      text,
    }),
  });
  if (!response.ok) {
    const detail = (await response.text().catch(() => "")).slice(0, 300);
    console.warn(`Resend ${response.status}: ${detail}`);
    throw new HttpError(
      502,
      "email_failed",
      "Не удалось отправить письмо. Попробуйте позже.",
    );
  }
}

async function sendVerificationEmail(request, env, account) {
  if (!account.email) return false;
  const token = randomToken();
  const tokenHash = await sha256Hex(new TextEncoder().encode(token));
  const expires = Date.now() + VERIFY_TTL_MS;
  await env.DB.prepare(
    "UPDATE accounts SET verify_token_hash = ?1, verify_expires = ?2 WHERE id = ?3",
  )
    .bind(tokenHash, expires, account.id)
    .run();
  const link = `${siteOrigin(request, env)}/verify-email?token=${encodeURIComponent(token)}`;
  const name = escapeHtml(account.name);
  try {
    await sendMail(env, {
      to: account.email,
      subject: "Подтверждение почты Lunex",
      text: [
        `Здравствуйте, ${account.name}!`,
        "",
        "Подтвердите почту для аккаунта Lunex:",
        link,
        "",
        "Ссылка действует 24 часа. Если вы не регистрировались в Lunex, просто удалите письмо.",
      ].join("\n"),
      html: `
        <div style="font-family:Arial,sans-serif;max-width:560px;margin:0 auto;color:#1d1b20">
          <h2 style="margin:0 0 16px">Подтверждение почты Lunex</h2>
          <p>Здравствуйте, <b>${name}</b>!</p>
          <p>Подтвердите почту для аккаунта Lunex.</p>
          <p style="margin:24px 0">
            <a href="${link}" style="display:inline-block;padding:12px 20px;border-radius:10px;background:#2f6b46;color:#fff;text-decoration:none">Подтвердить почту</a>
          </p>
          <p style="font-size:13px;color:#5f5b66">Ссылка действует 24 часа. Если вы не регистрировались в Lunex, просто удалите письмо.</p>
        </div>`,
    });
    return true;
  } catch (error) {
    console.warn(`Не удалось отправить подтверждение: ${error}`);
    return false;
  }
}

async function sendPasswordResetEmail(request, env, account) {
  const token = randomToken();
  const tokenHash = await sha256Hex(new TextEncoder().encode(token));
  const expires = Date.now() + RESET_TTL_MS;
  await env.DB.prepare(
    "UPDATE accounts SET reset_token_hash = ?1, reset_expires = ?2 WHERE id = ?3",
  )
    .bind(tokenHash, expires, account.id)
    .run();
  const link = `${siteOrigin(request, env)}/reset-password?token=${encodeURIComponent(token)}`;
  const name = escapeHtml(account.name);
  await sendMail(env, {
    to: account.email,
    subject: "Сброс пароля Lunex",
    text: [
      `Здравствуйте, ${account.name}!`,
      "",
      "Чтобы задать новый пароль Lunex, откройте ссылку:",
      link,
      "",
      "Ссылка действует 1 час. Если вы не запрашивали сброс, просто удалите письмо.",
    ].join("\n"),
    html: `
      <div style="font-family:Arial,sans-serif;max-width:560px;margin:0 auto;color:#1d1b20">
        <h2 style="margin:0 0 16px">Сброс пароля Lunex</h2>
        <p>Здравствуйте, <b>${name}</b>!</p>
        <p>Чтобы задать новый пароль, нажмите кнопку ниже.</p>
        <p style="margin:24px 0">
          <a href="${link}" style="display:inline-block;padding:12px 20px;border-radius:10px;background:#2f6b46;color:#fff;text-decoration:none">Задать новый пароль</a>
        </p>
        <p style="font-size:13px;color:#5f5b66">Ссылка действует 1 час. Если вы не запрашивали сброс, просто удалите письмо.</p>
      </div>`,
  });
}

async function verifyEmailToken(env, token) {
  if (!token || token.length < 16 || token.length > 256) {
    throw new HttpError(400, "invalid_token", "Ссылка подтверждения недействительна.");
  }
  const tokenHash = await sha256Hex(new TextEncoder().encode(token));
  const row = await env.DB.prepare(
    "SELECT id, email, verify_expires FROM accounts WHERE verify_token_hash = ?1",
  )
    .bind(tokenHash)
    .first();
  if (!row || Number(row.verify_expires || 0) < Date.now()) {
    throw new HttpError(400, "invalid_token", "Ссылка подтверждения истекла.");
  }
  await env.DB.prepare(
    `UPDATE accounts
     SET email_verified = 1, verify_token_hash = NULL, verify_expires = NULL,
         updated_at = ?1
     WHERE id = ?2`,
  )
    .bind(Date.now(), row.id)
    .run();
}

async function accountEmailVerify(request, env) {
  const body = await jsonBody(request);
  await verifyEmailToken(env, String(body.token || "").trim());
  return json({ ok: true });
}

async function accountEmailResend(request, env) {
  const auth = await requireAuth(request, env);
  if (!auth.account.email) {
    throw new HttpError(
      400,
      "email_missing",
      "Сначала укажите почту в настройках аккаунта Lunex.",
    );
  }
  const ip = clientIp(request);
  if (
    !(await allowAttempt(env, `verify:${auth.account.id}`, 5, 60 * 60 * 1000)) ||
    !(await allowAttempt(env, `verify-ip:${ip}`, 10, 60 * 60 * 1000))
  ) {
    throw new HttpError(
      429,
      "rate_limited",
      "Слишком много писем. Попробуйте позже.",
    );
  }
  const sent = await sendVerificationEmail(request, env, auth.account);
  if (!sent) {
    throw new HttpError(
      503,
      "email_unavailable",
      "Не удалось отправить письмо. Попробуйте позже.",
    );
  }
  return json({ ok: true, sent: true });
}

async function accountPasswordForgot(request, env) {
  const body = await jsonBody(request);
  const email = cleanEmail(body.email);
  if (!email) {
    throw new HttpError(400, "invalid_email", "Укажите адрес почты.");
  }
  const ip = clientIp(request);
  const allowed =
    (await allowAttempt(env, `forgot-ip:${ip}`, 10, 60 * 60 * 1000)) &&
    (await allowAttempt(env, `forgot-email:${email.toLowerCase()}`, 5, 60 * 60 * 1000));
  if (!allowed) {
    return json({ ok: true });
  }

  const row = await env.DB.prepare(
    `SELECT id, name, email FROM accounts
     WHERE lower(email) = ?1 AND email_verified = 1`,
  )
    .bind(email.toLowerCase())
    .first();
  if (row) {
    try {
      await sendPasswordResetEmail(request, env, row);
    } catch (error) {
      console.warn(`Не удалось отправить сброс пароля: ${error}`);
    }
  }
  return json({ ok: true });
}

async function resetPasswordWithToken(env, token, password) {
  if (!token || token.length < 16 || token.length > 256) {
    throw new HttpError(400, "invalid_token", "Ссылка сброса недействительна.");
  }
  const passwordHash = await hashPassword(cleanPassword(password));
  const tokenHash = await sha256Hex(new TextEncoder().encode(token));
  const row = await env.DB.prepare(
    "SELECT id, reset_expires FROM accounts WHERE reset_token_hash = ?1",
  )
    .bind(tokenHash)
    .first();
  if (!row || Number(row.reset_expires || 0) < Date.now()) {
    throw new HttpError(400, "invalid_token", "Ссылка сброса истекла.");
  }
  const now = Date.now();
  await env.DB.prepare(
    `UPDATE accounts
     SET password_hash = ?1, reset_token_hash = NULL, reset_expires = NULL,
         email_verified = 1, updated_at = ?2
     WHERE id = ?3`,
  )
    .bind(passwordHash, now, row.id)
    .run();
  await env.DB.prepare("DELETE FROM sessions WHERE account_id = ?1")
    .bind(row.id)
    .run();
}

async function accountPasswordReset(request, env) {
  const body = await jsonBody(request);
  await resetPasswordWithToken(
    env,
    String(body.token || "").trim(),
    String(body.password || ""),
  );
  return json({ ok: true });
}

function htmlPage(title, body, status = 200) {
  return new Response(
    `<!doctype html>
<html lang="ru">
<head>
  <meta charset="utf-8" />
  <meta name="viewport" content="width=device-width, initial-scale=1" />
  <title>${escapeHtml(title)}</title>
  <style>
    :root { color-scheme: light dark; }
    body { margin: 0; min-height: 100vh; display: grid; place-items: center;
      background: #f7f4f9; color: #1d1b20; font: 16px/1.55 Arial, sans-serif; }
    main { width: min(520px, calc(100% - 32px)); background: #fff; border-radius: 20px;
      padding: 32px; box-shadow: 0 10px 30px rgba(35, 30, 45, .08); }
    h1 { margin: 0 0 12px; font-size: 24px; }
    p { margin: 0 0 12px; color: #5f5b66; }
    a { color: #2f6b46; }
    label { display: block; margin: 18px 0 6px; font-weight: 700; }
    input { width: 100%; box-sizing: border-box; padding: 12px 14px; border-radius: 10px;
      border: 1px solid #cfc9d6; font: inherit; }
    button { margin-top: 18px; width: 100%; padding: 12px 18px; border: 0; border-radius: 10px;
      background: #2f6b46; color: #fff; font: inherit; font-weight: 700; cursor: pointer; }
    .error { color: #a3342c; }
    @media (prefers-color-scheme: dark) {
      body { background: #17151b; color: #ece8f0; }
      main { background: #211e26; box-shadow: none; }
      p { color: #b9b2c2; }
      input { background: #17151b; color: #ece8f0; border-color: #4a4452; }
    }
  </style>
</head>
<body><main>${body}</main></body>
</html>`,
    {
      status,
      headers: {
        "Content-Type": "text/html; charset=utf-8",
        "Cache-Control": "no-store",
        "Referrer-Policy": "no-referrer",
        "X-Content-Type-Options": "nosniff",
      },
    },
  );
}

async function emailVerifyPage(request, env) {
  const url = new URL(request.url);
  try {
    await verifyEmailToken(env, url.searchParams.get("token") || "");
    return htmlPage(
      "Почта подтверждена",
      `<h1>Почта подтверждена</h1>
       <p>Теперь можно вернуться в Lunex. Сброс пароля по этой почте доступен.</p>`,
    );
  } catch (error) {
    const message =
      error instanceof HttpError ? error.message : "Не удалось подтвердить почту.";
    return htmlPage(
      "Ссылка недействительна",
      `<h1>Ссылка недействительна</h1><p class="error">${escapeHtml(message)}</p>
       <p>Запросите новое письмо в настройках аккаунта Lunex.</p>`,
      400,
    );
  }
}

async function resetPasswordPage(request, env) {
  const url = new URL(request.url);
  const token = url.searchParams.get("token") || "";
  const tokenHash = await sha256Hex(new TextEncoder().encode(token));
  const row = await env.DB.prepare(
    "SELECT id, reset_expires FROM accounts WHERE reset_token_hash = ?1",
  )
    .bind(tokenHash)
    .first();
  if (!token || !row || Number(row.reset_expires || 0) < Date.now()) {
    return htmlPage(
      "Ссылка недействительна",
      `<h1>Ссылка недействительна</h1>
       <p class="error">Ссылка сброса истекла или уже использована.</p>
       <p>Запросите новую ссылку на экране входа Lunex.</p>`,
      400,
    );
  }
  return htmlPage(
    "Новый пароль Lunex",
    `<h1>Новый пароль Lunex</h1>
     <p>Придумайте пароль от 8 до 128 символов.</p>
     <form method="post" action="/reset-password">
       <input type="hidden" name="token" value="${escapeHtml(token)}" />
       <label for="password">Новый пароль</label>
       <input id="password" name="password" type="password" minlength="8" maxlength="128"
         autocomplete="new-password" required />
       <button type="submit">Сохранить пароль</button>
     </form>`,
  );
}

async function resetPasswordSubmit(request, env) {
  let form;
  try {
    form = await request.formData();
  } catch {
    return htmlPage(
      "Ошибка",
      `<h1>Ошибка</h1><p class="error">Некорректная форма.</p>`,
      400,
    );
  }
  try {
    await resetPasswordWithToken(
      env,
      String(form.get("token") || ""),
      String(form.get("password") || ""),
    );
    return htmlPage(
      "Пароль изменён",
      `<h1>Пароль изменён</h1>
       <p>Все старые сессии завершены. Вернитесь в Lunex и войдите с новым паролем.</p>`,
    );
  } catch (error) {
    const message =
      error instanceof HttpError ? error.message : "Не удалось изменить пароль.";
    return htmlPage(
      "Ошибка",
      `<h1>Ошибка</h1><p class="error">${escapeHtml(message)}</p>
       <p>Запросите новую ссылку на экране входа Lunex.</p>`,
      400,
    );
  }
}

async function gallery(request, env) {
  const url = new URL(request.url);
  const limit = Math.min(
    48,
    Math.max(1, Number(url.searchParams.get("limit") || GALLERY_PAGE) || GALLERY_PAGE),
  );
  let updatedAt = Number.MAX_SAFE_INTEGER;
  let accountId = "\uffff";
  const cursor = url.searchParams.get("cursor") || "";
  if (cursor) {
    const separator = cursor.indexOf(":");
    if (separator > 0) {
      const parsed = Number(cursor.slice(0, separator));
      if (Number.isFinite(parsed) && parsed > 0) {
        updatedAt = parsed;
        accountId = cursor.slice(separator + 1);
      }
    }
  }

  const rows = await env.DB.prepare(
    `SELECT account_id, hash, model, updated_at, name FROM (
       SELECT s.account_id AS account_id, s.hash AS hash, s.model AS model,
              s.updated_at AS updated_at, a.name AS name
       FROM skins s JOIN accounts a ON a.id = s.account_id
       WHERE s.hidden = 0
       UNION ALL
       SELECT uuid AS account_id, hash, model, updated_at, name
       FROM offline_skins
     )
     WHERE updated_at < ?1 OR (updated_at = ?1 AND account_id < ?2)
     ORDER BY updated_at DESC, account_id DESC
     LIMIT ?3`,
  )
    .bind(updatedAt, accountId, limit + 1)
    .all();
  const results = Array.isArray(rows.results) ? rows.results : [];
  const page = results.slice(0, limit);
  const origin = new URL(request.url).origin;
  const items = page.map((row) => ({
    id: row.account_id,
    name: row.name,
    uuid: offlineUuid(row.name),
    model: row.model === "slim" ? "slim" : "default",
    hash: row.hash,
    textureUrl: `${origin}/textures/${row.hash}`,
    updatedAt: Number(row.updated_at),
  }));
  const last = items[items.length - 1];
  const nextCursor =
    results.length > limit && last
      ? `${last.updatedAt}:${last.id}`
      : null;
  return json(
    { items, nextCursor },
    200,
    { "Cache-Control": "public, max-age=15" },
  );
}

/* --------------------------------- Skins ---------------------------------- */

async function upload(request, env) {
  const auth = await requireAuth(request, env);
  const body = await jsonBody(request);
  const name = auth.account.name;

  if (body.name !== undefined && String(body.name).trim().toLowerCase() !== name.toLowerCase()) {
    throw new HttpError(
      403,
      "nickname_mismatch",
      "Публиковать скин можно только для своего ника.",
    );
  }

  const model = body.model === "slim" ? "slim" : "default";
  const sanitized = decodeSkinImage(body);

  const uuid = offlineUuid(name);
  const hash = await sha256Hex(sanitized);
  const now = Date.now();
  await env.SKINS.put(`texture:${hash}`, sanitized, {
    metadata: { contentType: "image/png" },
  });
  await env.SKINS.put(
    `profile:${uuid}`,
    JSON.stringify({
      accountId: auth.account.id,
      name,
      model,
      hash,
      updatedAt: now,
    }),
  );
  await env.SKINS.put(`name:${auth.account.name_key}`, uuid);
  await env.DB.prepare(
    `INSERT INTO skins (account_id, hash, model, updated_at, hidden)
     VALUES (?1, ?2, ?3, ?4, 0)
     ON CONFLICT(account_id) DO UPDATE SET
       hash = excluded.hash,
       model = excluded.model,
       updated_at = excluded.updated_at,
       hidden = 0`,
  )
    .bind(auth.account.id, hash, model, now)
    .run();
  // A nickname can be registered after it was published anonymously.
  await env.DB.prepare("DELETE FROM offline_skins WHERE name_key = ?1")
    .bind(auth.account.name_key)
    .run();
  await purgeSkinCache(request, name);

  return json({ ok: true, uuid, hash });
}

/**
 * Decodes and sanitizes the PNG payload shared by the authenticated and the
 * offline publish endpoints.
 */
function decodeSkinImage(body) {
  if (typeof body.image !== "string" || body.image.length === 0) {
    throw new HttpError(400, "invalid_image", "Не передано изображение скина.");
  }
  // Reject oversized payloads before allocating the decoded buffer.
  if (body.image.length > Math.ceil((MAX_SKIN_BYTES * 4) / 3) + 8) {
    throw new HttpError(
      413,
      "invalid_image",
      `Размер PNG должен быть от 1 до ${MAX_SKIN_BYTES} байт.`,
    );
  }

  let decoded;
  try {
    decoded = base64ToBytes(body.image);
  } catch {
    throw new HttpError(400, "invalid_image", "Скин должен быть base64 PNG.");
  }
  if (decoded.length === 0 || decoded.length > MAX_SKIN_BYTES) {
    throw new HttpError(
      413,
      "invalid_image",
      `Размер PNG должен быть от 1 до ${MAX_SKIN_BYTES} байт.`,
    );
  }

  try {
    return sanitizePng(decoded);
  } catch (error) {
    throw new HttpError(
      400,
      "invalid_image",
      error instanceof Error ? error.message : "Некорректный PNG.",
    );
  }
}

/**
 * Publishes the skin of an offline account without a Lunex registration.
 *
 * Offline nicknames already have deterministic UUIDs, so the service only
 * needs the nickname and the PNG. Registered nicknames are intentionally
 * rejected so a stranger cannot overwrite the skin of a real Lunex account.
 */
async function uploadOffline(request, env) {
  const body = await jsonBody(request);
  const name = cleanName(body.name);
  const nameKey = name.toLowerCase();
  const model = body.model === "slim" ? "slim" : "default";
  const ip = clientIp(request);

  const registered = await env.DB.prepare(
    "SELECT id FROM accounts WHERE name_key = ?1",
  )
    .bind(nameKey)
    .first();
  if (registered) {
    // Registered accounts keep control of their skin once they published one
    // or had one published for them. An empty account row (for example a
    // leftover nickname from launcher registration) must not block the owner
    // of the local offline account from publishing their skin.
    const existingSkin = await env.DB.prepare(
      "SELECT 1 AS found FROM skins WHERE account_id = ?1 LIMIT 1",
    )
      .bind(registered.id)
      .first();
    if (existingSkin) {
      throw new HttpError(
        403,
        "nickname_registered",
        "Этот ник закреплён за аккаунтом Lunex. Войдите, чтобы обновить скин.",
      );
    }
  }

  const allowed =
    (await allowAttempt(env, `skin-offline-ip:${ip}`, 30, 60 * 60 * 1000)) &&
    (await allowAttempt(env, `skin-offline-name:${nameKey}`, 10, 60 * 60 * 1000));
  if (!allowed) {
    throw new HttpError(
      429,
      "rate_limited",
      "Слишком много обновлений скина. Попробуйте позже.",
    );
  }

  const sanitized = decodeSkinImage(body);
  const uuid = offlineUuid(name);
  const hash = await sha256Hex(sanitized);
  const now = Date.now();

  await env.SKINS.put(`texture:${hash}`, sanitized, {
    metadata: { contentType: "image/png" },
  });
  await env.SKINS.put(
    `profile:${uuid}`,
    JSON.stringify({ name, model, hash, updatedAt: now }),
  );
  await env.SKINS.put(`name:${nameKey}`, uuid);
  await env.DB.prepare(
    "DELETE FROM offline_skins WHERE name_key = ?1 AND uuid <> ?2",
  )
    .bind(nameKey, uuid)
    .run();
  await env.DB.prepare(
    `INSERT INTO offline_skins (uuid, name, name_key, hash, model, updated_at)
     VALUES (?1, ?2, ?3, ?4, ?5, ?6)
     ON CONFLICT(uuid) DO UPDATE SET
       name = excluded.name,
       name_key = excluded.name_key,
       hash = excluded.hash,
       model = excluded.model,
       updated_at = excluded.updated_at`,
  )
    .bind(uuid, name, nameKey, hash, model, now)
    .run();
  await purgeSkinCache(request, name);

  return json({ ok: true, uuid, hash });
}

/** Removes an anonymously published offline skin. */
async function unpublishOffline(request, env) {
  let name = "";
  try {
    const url = new URL(request.url);
    name = url.searchParams.get("name") || "";
    if (!name) {
      const body = await request.json();
      name = typeof body?.name === "string" ? body.name : "";
    }
  } catch {
    name = "";
  }
  const clean = cleanName(name);
  const nameKey = clean.toLowerCase();
  const uuid = offlineUuid(clean);

  const row = await env.DB.prepare(
    "SELECT hash FROM offline_skins WHERE uuid = ?1",
  )
    .bind(uuid)
    .first();
  if (!row) return json({ ok: true });

  await env.DB.prepare("DELETE FROM offline_skins WHERE uuid = ?1")
    .bind(uuid)
    .run();
  await env.SKINS.delete(`profile:${uuid}`);
  const mapped = await env.SKINS.get(`name:${nameKey}`);
  if (mapped === uuid) {
    await env.SKINS.delete(`name:${nameKey}`);
  }
  const other = await env.DB.prepare(
    `SELECT 1 AS used FROM skins WHERE hash = ?1
     UNION ALL
     SELECT 1 AS used FROM offline_skins WHERE hash = ?1
     LIMIT 1`,
  )
    .bind(row.hash)
    .first();
  if (!other) {
    await env.SKINS.delete(`texture:${row.hash}`);
  }
  await purgeSkinCache(request, clean);
  return json({ ok: true });
}

/**
 * Removes a published nickname. Idempotent: deleting an unknown or already
 * removed nickname succeeds, so the launcher can retry safely.
 */
async function unpublish(request, env) {
  const auth = await requireAuth(request, env);
  const uuid = offlineUuid(auth.account.name);
  await env.SKINS.delete(`profile:${uuid}`);
  const mapped = await env.SKINS.get(`name:${auth.account.name_key}`);
  if (mapped === uuid) {
    await env.SKINS.delete(`name:${auth.account.name_key}`);
  }
  await env.DB.prepare("DELETE FROM skins WHERE account_id = ?1")
    .bind(auth.account.id)
    .run();
  await purgeSkinCache(request, auth.account.name);
  return json({ ok: true });
}

/* ------------------------------- PNG handling ------------------------------ */

function sanitizePng(input) {
  const signature = [0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a];
  if (input.length < 8 || signature.some((byte, index) => input[index] !== byte)) {
    throw new Error("Файл не является PNG.");
  }

  const allowed = new Set(["IHDR", "PLTE", "IDAT", "IEND", "tRNS"]);
  const chunks = [input.slice(0, 8)];
  let offset = 8;
  let width = 0;
  let height = 0;
  let hasHeader = false;
  let hasData = false;
  let hasEnd = false;
  let chunkIndex = 0;

  while (offset + 12 <= input.length) {
    const length = readUint32(input, offset);
    const end = offset + 12 + length;
    if (length > input.length || end > input.length) {
      throw new Error("Повреждённая структура PNG.");
    }
    const type = String.fromCharCode(
      input[offset + 4],
      input[offset + 5],
      input[offset + 6],
      input[offset + 7],
    );
    if (hasEnd) {
      throw new Error("Лишние данные после IEND.");
    }
    if (chunkIndex === 0 && type !== "IHDR") {
      throw new Error("Первым чанком PNG должен быть IHDR.");
    }
    if (type === "IHDR") {
      if (hasHeader) throw new Error("Повторный IHDR.");
      if (length !== 13) throw new Error("Повреждённый IHDR.");
      width = readUint32(input, offset + 8);
      height = readUint32(input, offset + 12);
      hasHeader = true;
    }
    if (type === "IDAT") hasData = true;
    if (type === "IEND") {
      if (length !== 0) throw new Error("Повреждённый IEND.");
      hasEnd = true;
    }
    if (allowed.has(type)) {
      const expected = readUint32(input, offset + 8 + length);
      const actual = crc32(input.subarray(offset + 4, offset + 8 + length));
      if (expected !== actual) {
        throw new Error("CRC-сумма чанка PNG не совпала.");
      }
      chunks.push(input.slice(offset, end));
    }
    offset = end;
    chunkIndex += 1;
    if (type === "IEND") break;
  }

  if (!hasHeader || !hasData || !hasEnd) {
    throw new Error("PNG должен содержать IHDR, IDAT и IEND.");
  }
  if (offset !== input.length) {
    throw new Error("Лишние данные после IEND.");
  }
  if (width === 0 || height === 0) {
    throw new Error("Пустое изображение.");
  }
  if (
    width % 64 !== 0 ||
    height % 32 !== 0 ||
    width > MAX_SKIN_DIMENSION ||
    height > MAX_SKIN_DIMENSION
  ) {
    throw new Error(
      `Размер скина должен быть кратен 64×32 и не больше ${MAX_SKIN_DIMENSION}×${MAX_SKIN_DIMENSION}.`,
    );
  }

  const total = chunks.reduce((sum, chunk) => sum + chunk.length, 0);
  const output = new Uint8Array(total);
  let position = 0;
  for (const chunk of chunks) {
    output.set(chunk, position);
    position += chunk.length;
  }
  return output;
}

const CRC_TABLE = (() => {
  const table = new Uint32Array(256);
  for (let index = 0; index < 256; index += 1) {
    let value = index;
    for (let bit = 0; bit < 8; bit += 1) {
      value = value & 1 ? 0xedb88320 ^ (value >>> 1) : value >>> 1;
    }
    table[index] = value >>> 0;
  }
  return table;
})();

function crc32(bytes) {
  let crc = 0xffffffff;
  for (const byte of bytes) {
    crc = CRC_TABLE[(crc ^ byte) & 0xff] ^ (crc >>> 8);
  }
  return (crc ^ 0xffffffff) >>> 0;
}

function readUint32(bytes, offset) {
  return (
    ((bytes[offset] << 24) |
      (bytes[offset + 1] << 16) |
      (bytes[offset + 2] << 8) |
      bytes[offset + 3]) >>>
    0
  );
}

/* --------------------------------- Crypto --------------------------------- */

async function signValue(value, env) {
  const key = JSON.parse(env.SIGNING_KEY);
  const digest = new Uint8Array(
    await crypto.subtle.digest("SHA-1", new TextEncoder().encode(value)),
  );
  const sha1Der = Uint8Array.from([
    0x30, 0x21, 0x30, 0x09, 0x06, 0x05, 0x2b, 0x0e, 0x03, 0x02, 0x1a, 0x05,
    0x00, 0x04, 0x14,
  ]);
  const t = new Uint8Array(sha1Der.length + digest.length);
  t.set(sha1Der, 0);
  t.set(digest, sha1Der.length);

  const n = base64UrlToBigInt(key.n);
  const d = base64UrlToBigInt(key.d);
  const size = Math.ceil(n.toString(2).length / 8);
  const padding = size - t.length - 3;
  if (padding < 8) throw new Error("RSA key is too small");

  const encoded = new Uint8Array(size);
  encoded[0] = 0x00;
  encoded[1] = 0x01;
  encoded.fill(0xff, 2, 2 + padding);
  encoded[2 + padding] = 0x00;
  encoded.set(t, 3 + padding);

  const signature = modPow(bytesToBigInt(encoded), d, n);
  return bytesToBase64(bigIntToBytes(signature, size));
}

async function sha256Hex(bytes) {
  const digest = new Uint8Array(await crypto.subtle.digest("SHA-256", bytes));
  return [...digest].map((byte) => byte.toString(16).padStart(2, "0")).join("");
}

function modPow(base, exponent, modulus) {
  let result = 1n;
  let value = base % modulus;
  let power = exponent;
  while (power > 0n) {
    if (power & 1n) result = (result * value) % modulus;
    value = (value * value) % modulus;
    power >>= 1n;
  }
  return result;
}

function bytesToBigInt(bytes) {
  let value = 0n;
  for (const byte of bytes) value = (value << 8n) | BigInt(byte);
  return value;
}

function bigIntToBytes(value, length) {
  const output = new Uint8Array(length);
  let current = value;
  for (let index = length - 1; index >= 0; index -= 1) {
    output[index] = Number(current & 0xffn);
    current >>= 8n;
  }
  return output;
}

function base64UrlToBigInt(value) {
  const base64 = value.replace(/-/g, "+").replace(/_/g, "/");
  const padded = base64 + "=".repeat((4 - (base64.length % 4)) % 4);
  return bytesToBigInt(base64ToBytes(padded));
}

/* --------------------------------- Helpers -------------------------------- */

function bytesToBase64(bytes) {
  let binary = "";
  for (const byte of bytes) binary += String.fromCharCode(byte);
  return btoa(binary);
}

function base64ToBytes(value) {
  const binary = atob(value.replace(/\s+/g, ""));
  const bytes = new Uint8Array(binary.length);
  for (let index = 0; index < binary.length; index += 1) {
    bytes[index] = binary.charCodeAt(index);
  }
  return bytes;
}

function json(data, status = 200, headers = {}) {
  return new Response(JSON.stringify(data), {
    status,
    headers: {
      ...CORS,
      "Content-Type": "application/json; charset=utf-8",
      ...headers,
    },
  });
}

/* ------------------------------ Offline UUID ------------------------------ */

// UUID.nameUUIDFromBytes(("OfflinePlayer:" + name).getBytes(UTF_8))
function offlineUuid(name) {
  const bytes = md5(new TextEncoder().encode(`OfflinePlayer:${name}`));
  bytes[6] = (bytes[6] & 0x0f) | 0x30;
  bytes[8] = (bytes[8] & 0x3f) | 0x80;
  return [...bytes].map((byte) => byte.toString(16).padStart(2, "0")).join("");
}

// Compact MD5 (RFC 1321). Only used for the deterministic offline UUID.
function md5(input) {
  const shifts = [
    7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 5, 9, 14, 20,
    5, 9, 14, 20, 5, 9, 14, 20, 5, 9, 14, 20, 4, 11, 16, 23, 4, 11, 16, 23, 4,
    11, 16, 23, 4, 11, 16, 23, 6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21, 6,
    10, 15, 21,
  ];
  const constants = new Uint32Array(64);
  for (let index = 0; index < 64; index += 1) {
    constants[index] = Math.floor(
      Math.abs(Math.sin(index + 1)) * 0x100000000,
    );
  }

  const bitLength = input.length * 8;
  const paddedLength = ((input.length + 8) >> 6) * 64 + 64;
  const padded = new Uint8Array(paddedLength);
  padded.set(input);
  padded[input.length] = 0x80;
  const view = new DataView(padded.buffer);
  view.setUint32(paddedLength - 8, bitLength >>> 0, true);
  view.setUint32(paddedLength - 4, Math.floor(bitLength / 0x100000000), true);

  let a0 = 0x67452301;
  let b0 = 0xefcdab89;
  let c0 = 0x98badcfe;
  let d0 = 0x10325476;

  for (let offset = 0; offset < paddedLength; offset += 64) {
    const words = new Uint32Array(16);
    for (let index = 0; index < 16; index += 1) {
      words[index] = view.getUint32(offset + index * 4, true);
    }
    let a = a0;
    let b = b0;
    let c = c0;
    let d = d0;
    for (let index = 0; index < 64; index += 1) {
      let f;
      let g;
      if (index < 16) {
        f = (b & c) | (~b & d);
        g = index;
      } else if (index < 32) {
        f = (d & b) | (~d & c);
        g = (5 * index + 1) % 16;
      } else if (index < 48) {
        f = b ^ c ^ d;
        g = (3 * index + 5) % 16;
      } else {
        f = c ^ (b | ~d);
        g = (7 * index) % 16;
      }
      const previousD = d;
      d = c;
      c = b;
      const sum = (a + f + constants[index] + words[g]) >>> 0;
      b = (b + ((sum << shifts[index]) | (sum >>> (32 - shifts[index])))) >>> 0;
      a = previousD;
    }
    a0 = (a0 + a) >>> 0;
    b0 = (b0 + b) >>> 0;
    c0 = (c0 + c) >>> 0;
    d0 = (d0 + d) >>> 0;
  }

  const output = new Uint8Array(16);
  const outputView = new DataView(output.buffer);
  outputView.setUint32(0, a0, true);
  outputView.setUint32(4, b0, true);
  outputView.setUint32(8, c0, true);
  outputView.setUint32(12, d0, true);
  return output;
}
