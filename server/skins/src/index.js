/**
 * Lunex Skins — minimal Yggdrasil-compatible skin service.
 *
 * Endpoints:
 *   GET  /                                            API metadata for authlib-injector
 *   GET  /sessionserver/session/minecraft/profile/:id Profile + signed textures property
 *   POST /api/profiles/minecraft                      Batch profile lookup by name
 *   GET  /textures/:hash                              PNG texture
 *   GET  /skins/:name.json                            CustomSkinLoader (CustomSkinAPI) source
 *   POST /api/skin                                    Publish an offline skin
 *   DELETE /api/skin                                  Remove a published skin
 *   GET  /health                                      Liveness probe
 *
 * Profiles that are not published in Lunex Skins are resolved through Mojang
 * (with a PlayerDB fallback, because Mojang blocks Workers egress), so
 * Microsoft-account players keep their normal skins on mixed servers.
 *
 * Storage: Workers KV (binding SKINS).
 * Secrets: SIGNING_KEY = {"n":"...","e":"AQAB","d":"..."} (base64url, RSA private key)
 * Vars:    PUBLIC_KEY_PEM = PEM-encoded RSA public key
 */

const MAX_SKIN_BYTES = 128 * 1024;
const MAX_SKIN_DIMENSION = 1024;
const NAME_RE = /^[A-Za-z0-9_]{3,16}$/;

const CORS = {
  "Access-Control-Allow-Origin": "*",
  "Access-Control-Allow-Methods": "GET, POST, DELETE, OPTIONS",
  "Access-Control-Allow-Headers": "Content-Type",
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

  if (request.method === "POST" && path === "/api/skin") {
    return upload(request, env);
  }

  if (request.method === "DELETE" && path === "/api/skin") {
    return unpublish(request, env);
  }

  return json({ error: "not_found", errorMessage: "Unknown endpoint" }, 404);
}

async function profile(request, env, rawUuid) {
  const uuid = rawUuid.replace(/-/g, "").toLowerCase();
  const raw = await env.SKINS.get(`profile:${uuid}`);
  if (!raw) {
    return proxyMojangProfile(request, uuid);
  }
  const record = JSON.parse(raw);
  const origin = new URL(request.url).origin;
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
  return json(
    {
      id: uuid,
      name: record.name,
      properties: [{ name: "textures", value, signature }],
    },
    200,
    { "Cache-Control": "public, max-age=30" },
  );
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
  const uuid = await env.SKINS.get(`name:${name.toLowerCase()}`);
  if (!uuid) {
    return json({ error: "not_found", errorMessage: "Skin not found" }, 404);
  }
  const raw = await env.SKINS.get(`profile:${uuid}`);
  if (!raw) {
    return json({ error: "not_found", errorMessage: "Skin not found" }, 404);
  }
  const record = JSON.parse(raw);
  const origin = new URL(request.url).origin;
  return json(
    {
      skin: `${origin}/textures/${record.hash}`,
      model: record.model === "slim" ? "slim" : "default",
    },
    200,
    { "Cache-Control": "public, max-age=60" },
  );
}

async function upload(request, env) {
  const contentType = request.headers.get("content-type") || "";
  if (!contentType.includes("application/json")) {
    return json(
      { error: "bad_request", errorMessage: "Expected application/json" },
      415,
    );
  }
  const contentLength = Number(request.headers.get("content-length") || "0");
  if (contentLength > 512 * 1024) {
    return json(
      { error: "payload_too_large", errorMessage: "Запрос слишком большой." },
      413,
    );
  }

  let body;
  try {
    body = await request.json();
  } catch {
    return json(
      { error: "bad_request", errorMessage: "Malformed JSON" },
      400,
    );
  }

  const name = typeof body.name === "string" ? body.name.trim() : "";
  if (!NAME_RE.test(name)) {
    return json(
      {
        error: "invalid_name",
        errorMessage: "Ник: 3–16 символов, латиница, цифры и подчёркивание.",
      },
      400,
    );
  }
  const token = typeof body.token === "string" ? body.token.trim() : "";
  if (token.length < 16 || token.length > 256) {
    return json(
      { error: "invalid_token", errorMessage: "Некорректный токен публикации." },
      400,
    );
  }
  const model = body.model === "slim" ? "slim" : "default";
  if (typeof body.image !== "string" || body.image.length === 0) {
    return json(
      { error: "invalid_image", errorMessage: "Не передано изображение скина." },
      400,
    );
  }
  // Reject oversized payloads before allocating the decoded buffer.
  if (body.image.length > Math.ceil((MAX_SKIN_BYTES * 4) / 3) + 8) {
    return json(
      {
        error: "invalid_image",
        errorMessage: `Размер PNG должен быть от 1 до ${MAX_SKIN_BYTES} байт.`,
      },
      413,
    );
  }

  let decoded;
  try {
    decoded = base64ToBytes(body.image);
  } catch {
    return json(
      { error: "invalid_image", errorMessage: "Скин должен быть base64 PNG." },
      400,
    );
  }
  if (decoded.length === 0 || decoded.length > MAX_SKIN_BYTES) {
    return json(
      {
        error: "invalid_image",
        errorMessage: `Размер PNG должен быть от 1 до ${MAX_SKIN_BYTES} байт.`,
      },
      413,
    );
  }

  let sanitized;
  try {
    sanitized = sanitizePng(decoded);
  } catch (error) {
    return json(
      {
        error: "invalid_image",
        errorMessage:
          error instanceof Error ? error.message : "Некорректный PNG.",
      },
      400,
    );
  }

  const uuid = offlineUuid(name);
  const tokenHash = await sha256Hex(new TextEncoder().encode(token));
  const existingRaw = await env.SKINS.get(`profile:${uuid}`);
  if (existingRaw) {
    const existing = JSON.parse(existingRaw);
    if (existing.tokenHash !== tokenHash) {
      return json(
        {
          error: "nickname_taken",
          errorMessage:
            "Этот ник уже закреплён за другим устройством Lunex. Обновлять и удалять скин может только устройство, где он был впервые опубликован.",
        },
        409,
      );
    }
  }

  const hash = await sha256Hex(sanitized);
  await env.SKINS.put(`texture:${hash}`, sanitized, {
    metadata: { contentType: "image/png" },
  });
  await env.SKINS.put(
    `profile:${uuid}`,
    JSON.stringify({
      name,
      model,
      hash,
      tokenHash,
      updatedAt: Date.now(),
    }),
  );
  await env.SKINS.put(`name:${name.toLowerCase()}`, uuid);

  return json({ ok: true, uuid, hash });
}

/**
 * Removes a published nickname. Idempotent: deleting an unknown or already
 * removed nickname succeeds, so the launcher can retry safely.
 */
async function unpublish(request, env) {
  let body;
  try {
    body = await request.json();
  } catch {
    return json({ error: "bad_request", errorMessage: "Malformed JSON" }, 400);
  }
  const name = typeof body.name === "string" ? body.name.trim() : "";
  const token = typeof body.token === "string" ? body.token.trim() : "";
  if (!NAME_RE.test(name) || token.length < 16) {
    return json(
      { error: "invalid_request", errorMessage: "Некорректный ник или токен." },
      400,
    );
  }

  const uuid = offlineUuid(name);
  const raw = await env.SKINS.get(`profile:${uuid}`);
  if (!raw) {
    return json({ ok: true });
  }
  const record = JSON.parse(raw);
  const tokenHash = await sha256Hex(new TextEncoder().encode(token));
  if (record.tokenHash !== tokenHash) {
    return json(
      {
        error: "nickname_taken",
        errorMessage:
          "Этот ник закреплён за другим устройством Lunex — удалить скин может только оно.",
      },
      409,
    );
  }
  await env.SKINS.delete(`profile:${uuid}`);
  const mapped = await env.SKINS.get(`name:${name.toLowerCase()}`);
  if (mapped === uuid) {
    await env.SKINS.delete(`name:${name.toLowerCase()}`);
  }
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
