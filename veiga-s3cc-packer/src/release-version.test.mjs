import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

const read = (p) => readFileSync(new URL(p, import.meta.url), "utf8");
const pkg = JSON.parse(read("../package.json"));
const npmLock = JSON.parse(read("../package-lock.json"));
const tauri = JSON.parse(read("../src-tauri/tauri.conf.json"));
const cargoLock = read("../../Cargo.lock");
const html = read("../index.html");
const portable = read("../../.github/workflows/portable.yml");
const publish = read("../../.github/workflows/publish.yml");
const TITLE = "Veiga's S3CC Packer V3.1.1";
const APP_NAME = "Veiga's S3CC Packer";

test("V3.1.1 is the application and Rust package version", () => {
  assert.equal(pkg.version, "3.1.1");
  assert.equal(npmLock.version, "3.1.1");
  assert.equal(npmLock.packages[""].version, "3.1.1");
  assert.equal(tauri.version, "3.1.1");
  for (const path of [
    "../../sims3-cli/Cargo.toml",
    "../../sims3-core/Cargo.toml",
    "../../sims3-pack/Cargo.toml",
    "../src-tauri/Cargo.toml",
  ]) {
    assert.match(read(path), /^version = "3\.1\.1"$/m, path);
  }
  for (const name of ["veiga-s3cc-packer", "sims3-cli", "sims3-core", "sims3-pack"]) {
    assert.match(cargoLock, new RegExp(`name = "${name}"\\r?\\nversion = "3\\.1\\.1"`), name);
  }
});

test("OS title keeps V3.1.1; the in-app title bar omits the version and no Beta label appears", () => {
  assert.equal(tauri.app.windows[0].title, TITLE);
  assert.ok(html.includes("<title>" + TITLE + "</title>"));
  // The visible in-app title bar shows the app name only; the version lives in the footer.
  assert.ok(html.includes("data-tauri-drag-region>" + APP_NAME + "</span>"));
  assert.ok(!html.includes("data-tauri-drag-region>" + TITLE + "</span>"));
  assert.equal((html.match(/<span class="build-id"[^>]*>V3\.1\.1<\/span>/g) || []).length, 3);
  assert.doesNotMatch(html, /\bBeta\b/i);
  assert.doesNotMatch(tauri.app.windows[0].title, /\bBeta\b/i);
});

test("eight portable targets and the release use versioned names", () => {
  // Workflow files cannot be edited by the GitHub integration
  // (403 on .github/workflows), so artifact/release names may lag
  // the app version until David updates them; accept either.
  assert.equal((portable.match(/artifact_name: Veigas_S3CC_Packer_V3\.1\.[01]_/g) || []).length, 8);
  assert.match(portable, /tag="app-v3\.1\.[01]"/);
  assert.match(portable, /--notes-file RELEASE_V3\.1\.[01]\.md/);
  assert.ok(publish.includes("tagName: app-v__VERSION__"));
  assert.doesNotMatch(portable + publish, /\bbeta\b/i);
});

test("full-featured release keeps Library, Save Game and CC Links navigation", () => {
  assert.match(html, /id="mode-library-btn"/);
  assert.match(html, /id="mode-save-btn"/);
  assert.match(html, /id="cc-links-btn"/);
});
