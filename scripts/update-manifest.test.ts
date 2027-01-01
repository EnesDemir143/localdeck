import { afterEach, beforeEach, expect, test } from "bun:test";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { buildManifest, plainNotes } from "./update-manifest";

// Made with `tauri signer generate` and `tauri signer sign` from keys that were thrown away.
// Every signature is of a file that holds "package\n".
const PUBKEY =
  "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IEUwMDgxNkUzREVFNTI0QjIKUldTeUpPWGU0eFlJNExTbGF3Q2xDdkJxR3FVU2dlR3hPQkpoWkpNTUhZbXlZOWxPbVVRbmNSa1YK";
const SIGNATURE =
  "dW50cnVzdGVkIGNvbW1lbnQ6IHNpZ25hdHVyZSBmcm9tIHRhdXJpIHNlY3JldCBrZXkKUlVTeUpPWGU0eFlJNEJ3MzZGWk1VejMwV2NZTXI3cE1OMHZza3k5bTZWeFZXRkU5QldpRzBaS3hIUHBzTzhHNGZ5UmFTZi9DZmlRdjY0OEVHSEw1TnZ3R2JUTUVzK2NsUlFnPQp0cnVzdGVkIGNvbW1lbnQ6IHRpbWVzdGFtcDoxNzk4ODIxMTM3CWZpbGU6YQl2ZXJzaW9uOjEuMi4zClNJUUZKdW1PVzNYa2F4SmlzYU1oNy9oM2JYT29UYTVPNnp1QmtvTWk5cll2R24wN2cwcWNLOEsvMUF2U3BrcklPUG5Pc09ncnozOHpKL0JjTVhnbERRPT0K";
const OTHER_KEY_SIGNATURE =
  "dW50cnVzdGVkIGNvbW1lbnQ6IHNpZ25hdHVyZSBmcm9tIHRhdXJpIHNlY3JldCBrZXkKUlVScS9aVk1ISC9wQWtaQmhHQ2RqckRmRTBMdUpGcE5HZGh4RnduMVZiVitYandQdlVpMWVhVS9tZVhwT05QMW44eEFjdjJLQ01nL1QvWWV5encxTlgybUlKd1ErUUI1VWdRPQp0cnVzdGVkIGNvbW1lbnQ6IHRpbWVzdGFtcDoxNzk4ODIxMTM4CWZpbGU6YQl2ZXJzaW9uOjEuMi4zCnFIeTBWOFRmMUwzVzdOaXRrWGJoRkNMTEpHMmZKem40TTB6QWJQdmk4dVU1bVJPN05oOSs3dVRzNyt2STFSYTRnYVZOdmJYdFZSLzVKZFhKS3VRWkRRPT0K";
const UNVERSIONED_SIGNATURE =
  "dW50cnVzdGVkIGNvbW1lbnQ6IHNpZ25hdHVyZSBmcm9tIHRhdXJpIHNlY3JldCBrZXkKUlVTeUpPWGU0eFlJNEE5YTR1L043akNBYzdDMzBnZWdXMWwvanZtRnpkaXJNdzlGeVp4VDIwZXZWb0UzbGNrdTBqTGpnR0JCNlN3QzdMemVpc1QxcnkyOUxJTHBZY1B6WWd3PQp0cnVzdGVkIGNvbW1lbnQ6IHRpbWVzdGFtcDoxNzk4ODIxMTM4CWZpbGU6YQpZelJ1NWFKS3BIVTZUV3hFUldLZGszcFJPWDZXdUFvaGRoaXZwczZtUGxZZm1vZDFhVDFYaG5QaGE3Q3YzbU1WT3lBRVFJbmZ0d0hIVm40aHUrZkdBUT09Cg==";

const APP = "LocalDeck_1.2.3_universal.app.tar.gz";
const APPIMAGE = "LocalDeck_1.2.3_amd64.AppImage";
const DEB = "LocalDeck_1.2.3_amd64.deb";

let folder: string;
const put = (file: string, content: string) => writeFileSync(join(folder, file), content);
const build = (version = "1.2.3") =>
  buildManifest({ folder, version, pubkey: PUBKEY, repository: "owner/app", notes: "- New" });

beforeEach(() => {
  folder = mkdtempSync(join(tmpdir(), "update-manifest-"));
  for (const file of [APP, APPIMAGE, DEB]) {
    put(file, "package\n");
    put(`${file}.sig`, SIGNATURE);
  }
});
afterEach(() => rmSync(folder, { recursive: true }));

test("lists every platform with its signed package", () => {
  const entry = (file: string) => ({
    signature: SIGNATURE,
    url: `https://github.com/owner/app/releases/download/v1.2.3/${file}`,
  });
  expect(build().platforms).toEqual({
    "darwin-aarch64": entry(APP),
    "darwin-x86_64": entry(APP),
    "linux-x86_64-appimage": entry(APPIMAGE),
    "linux-x86_64-deb": entry(DEB),
  });
});

test("refuses a package the app would reject", () => {
  put(DEB, "Package\n");
  expect(() => build()).toThrow("linux-x86_64-deb: LocalDeck_1.2.3_amd64.deb: the signature doesn't match the file");

  put(DEB, "package\n");
  put(`${DEB}.sig`, OTHER_KEY_SIGNATURE);
  expect(() => build()).toThrow("signed with another key");

  put(`${DEB}.sig`, UNVERSIONED_SIGNATURE);
  expect(() => build()).toThrow("not signed for version 1.2.3");

  const forged = Buffer.from(SIGNATURE, "base64").toString().replace("version:1.2.3", "version:9.9.9");
  put(`${DEB}.sig`, Buffer.from(forged).toString("base64"));
  expect(() => build()).toThrow("the signature's comment was changed");

  put(`${DEB}.sig`, "");
  expect(() => build()).toThrow("can't be read");
});

test("refuses a release without one of its packages or signatures", () => {
  rmSync(join(folder, `${APPIMAGE}.sig`));
  expect(() => build()).toThrow("linux-x86_64-appimage");
  put(`${APPIMAGE}.sig`, SIGNATURE);
  rmSync(join(folder, APP));
  expect(() => build()).toThrow("darwin-aarch64");
});

test("turns the changelog section into plain text without the install part", () => {
  const notes = [
    "Remote **control**.",
    "### What is new",
    "- Run `ssh` from [the page](https://example.com/a)",
    "### Install",
    "| macOS | `LocalDeck.dmg` |",
    "### Installed apps",
    "- Listed",
  ].join("\n");
  expect(plainNotes(notes)).toBe(
    "Remote control.\nWhat is new\n- Run ssh from the page\nInstalled apps\n- Listed",
  );
});
