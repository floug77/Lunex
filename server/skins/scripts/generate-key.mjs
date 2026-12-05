// Generates the RSA key pair used to sign Yggdrasil `textures` properties.
// The private key is printed to stdout as JSON (n/e/d, base64url) and must be
// stored as the `SIGNING_KEY` secret in Cloudflare, never committed.
// The public key is printed to stderr as PEM and is safe to publish.

import { generateKeyPairSync } from "node:crypto";

const { publicKey, privateKey } = generateKeyPairSync("rsa", {
  modulusLength: 2048,
  publicExponent: 0x10001,
});

const publicPem = publicKey.export({ type: "spki", format: "pem" }).toString();
const jwk = privateKey.export({ format: "jwk" });

process.stdout.write(
  JSON.stringify({ n: jwk.n, e: jwk.e, d: jwk.d }, null, 2) + "\n",
);
process.stderr.write(publicPem);
