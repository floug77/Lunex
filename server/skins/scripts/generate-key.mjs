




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
