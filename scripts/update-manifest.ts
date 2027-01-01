// Writes latest.json, the file an installed LocalDeck reads to find a new version, and refuses to
// if a package is missing or its signature would be rejected by the app. Run by the release workflow:
//   bun scripts/update-manifest.ts <folder with packages and .sig files> <notes.md>
import { createHash, createPublicKey, verify } from "node:crypto";
import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";

/** Linux entries name their package format: a plain `linux-x86_64` would offer a .deb install the AppImage. */
const PLATFORMS: Record<string, (version: string) => string> = {
  "darwin-aarch64": (version) => `LocalDeck_${version}_universal.app.tar.gz`,
  "darwin-x86_64": (version) => `LocalDeck_${version}_universal.app.tar.gz`,
  "linux-x86_64-appimage": (version) => `LocalDeck_${version}_amd64.AppImage`,
  "linux-x86_64-deb": (version) => `LocalDeck_${version}_amd64.deb`,
};

/** DER header that turns the 32 bytes of an Ed25519 public key into a key Node accepts. */
const ED25519_HEADER = Buffer.from("302a300506032b6570032100", "hex");

const decode = (text = "") => Buffer.from(text, "base64");

/**
 * Checks a minisign signature the way tauri-plugin-updater does, and that it was made for `version`.
 * Both `signature` and `pubkey` are the base64 of a whole minisign file, as Tauri writes them.
 * The format: https://jedisct1.github.io/minisign/#signature-format
 */
function checkSignature(data: Buffer, signature: string, pubkey: string, version: string) {
  const key = decode(decode(pubkey).toString().split("\n")[1]);
  const [, signatureLine, commentLine = "", globalLine] = decode(signature).toString().split("\n");
  const signed = decode(signatureLine);
  const comment = commentLine.replace(/^trusted comment: /, "");
  if (key.length !== 42 || signed.length !== 74) throw new Error("the signature or public key can't be read");
  if (!signed.subarray(2, 10).equals(key.subarray(2, 10))) throw new Error("signed with another key");

  const publicKey = createPublicKey({
    key: Buffer.concat([ED25519_HEADER, key.subarray(10)]),
    format: "der",
    type: "spki",
  });
  // "ED" signs the BLAKE2b hash of the file. Tauri makes no other kind.
  const hash = createHash("blake2b512").update(data).digest();
  if (signed.toString("latin1", 0, 2) !== "ED" || !verify(null, hash, publicKey, signed.subarray(10))) {
    throw new Error("the signature doesn't match the file");
  }
  const commented = Buffer.concat([signed.subarray(10), Buffer.from(comment)]);
  if (!verify(null, commented, publicKey, decode(globalLine))) {
    throw new Error("the signature's comment was changed");
  }
  // The manifest itself isn't signed. This keeps it from offering an old package as a new version.
  if (!comment.split("\t").includes(`version:${version}`)) {
    throw new Error(`not signed for version ${version}`);
  }
}

/** The app shows the notes as plain text, and how to install by hand is of no use there. */
export function plainNotes(markdown: string): string {
  return markdown
    .split(/^(?=### )/m)
    .filter((section) => !/^### Install\s/.test(section))
    .join("")
    .replace(/^#+ /gm, "")
    .replace(/\[([^\]]*)\]\([^)]*\)/g, "$1")
    .replace(/\*\*|`/g, "")
    .trim();
}

export interface Release {
  folder: string;
  version: string;
  /** Base64 of the minisign public key file, as in tauri.conf.json. */
  pubkey: string;
  /** `owner/name` on GitHub. */
  repository: string;
  /** The changelog section of this version. */
  notes: string;
}

export function buildManifest({ folder, version, pubkey, repository, notes }: Release) {
  const platforms: Record<string, { signature: string; url: string }> = {};
  for (const [platform, fileName] of Object.entries(PLATFORMS)) {
    const file = fileName(version);
    const path = join(folder, file);
    if (!existsSync(path) || !existsSync(`${path}.sig`)) {
      throw new Error(`${platform}: ${file} or its .sig is missing`);
    }
    const signature = readFileSync(`${path}.sig`, "utf8").trim();
    try {
      checkSignature(readFileSync(path), signature, pubkey, version);
    } catch (error) {
      throw new Error(`${platform}: ${file}: ${(error as Error).message}`);
    }
    platforms[platform] = {
      signature,
      url: `https://github.com/${repository}/releases/download/v${version}/${file}`,
    };
  }
  return { version, notes: plainNotes(notes), pub_date: new Date().toISOString(), platforms };
}

if (import.meta.main) {
  const [folder, notesFile] = process.argv.slice(2);
  const repository = process.env.GITHUB_REPOSITORY;
  if (!folder || !notesFile || !repository) {
    console.error("Usage: GITHUB_REPOSITORY=owner/name bun scripts/update-manifest.ts <folder> <notes.md>");
    process.exit(2);
  }
  const config = JSON.parse(readFileSync("src-tauri/tauri.conf.json", "utf8"));
  try {
    const manifest = buildManifest({
      folder,
      version: config.version,
      pubkey: config.plugins.updater.pubkey,
      repository,
      notes: readFileSync(notesFile, "utf8"),
    });
    writeFileSync(join(folder, "latest.json"), `${JSON.stringify(manifest, null, 2)}\n`);
    console.log(JSON.stringify(manifest, null, 2));
  } catch (error) {
    console.error(`::error::${(error as Error).message}`);
    process.exit(1);
  }
}
