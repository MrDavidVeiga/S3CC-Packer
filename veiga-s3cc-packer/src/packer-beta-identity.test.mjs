import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

const read = (p) => readFileSync(new URL(p, import.meta.url), "utf8");
const pkg = JSON.parse(read("../package.json"));
const npmLock = JSON.parse(read("../package-lock.json"));
const tauri = JSON.parse(read("../src-tauri/tauri.conf.json"));
const cargo = read("../src-tauri/Cargo.toml");
const cargoLock = read("../../Cargo.lock");
const html = read("../index.html");
const changelog = read("../../CHANGELOG.md");
const releasePolicy = read("../../BETAS_ATUAIS.md");
const portable = read("../../.github/workflows/portable.yml");
const publish = read("../../.github/workflows/publish.yml");

function currentBeta() {
  const m = tauri.app.windows[0].title.match(/ \| Beta ([12])$/);
  assert.ok(m, "Tauri window title must identify Beta 1 or Beta 2");
  return Number(m[1]);
}

test("Packer v3.1.0 metadata and top-level app title are consistent", () => {
  const beta = currentBeta();
  const title = "Veiga's S3CC Packer v3.1.0 | Beta " + beta;
  assert.equal(pkg.version, "3.1.0");
  assert.equal(npmLock.version, "3.1.0");
  assert.equal(npmLock.packages[""].version, "3.1.0");
  assert.equal(tauri.version, "3.1.0");
  assert.equal(tauri.app.windows[0].title, title);
  assert.match(cargo, /^version = "3\.1\.0"$/m);
  assert.match(cargoLock, /name = "veiga-s3cc-packer"\r?\nversion = "3\.1\.0"/);
  assert.ok(html.includes("<title>" + title + "</title>"));
  if (beta === 2) {
    assert.ok(html.includes("winui-window-title"));
    assert.ok(html.includes("data-tauri-drag-region>" + title + "</span>"));
  }
});

test("Both betas are separately identified for builds and manual releases", () => {
  const beta = currentBeta();
  assert.ok(portable.includes("v3.1.0-Beta" + beta));
  assert.equal((portable.match(/artifact_name: S3CC-Packer-v3\.1\.0-Beta[12]-/g) || []).length, 8);
  assert.ok(publish.includes("tagName: app-v__VERSION__-beta" + beta));
  assert.ok(publish.includes("Beta " + beta));
  assert.ok(changelog.includes("[3.1.0 Beta " + beta + "]"));
  assert.ok(releasePolicy.includes("beta/v3.1.0-beta1"));
  assert.ok(releasePolicy.includes("beta/v3.1.0-beta2"));
});

test("Beta 1 hides Library/Save Game navigation and rounds both outer panels", () => {
  const releaseConfig = read("./release-config.js");
  const css = read("./winui3-strict.css");
  const js = read("./app.js");
  assert.match(releaseConfig, /library:\s*false/);
  assert.match(releaseConfig, /saveGame:\s*false/);
  assert.match(html, /<body class="beta1-standard-only">/);
  for (const id of ["mode-library-btn", "mode-save-btn"]) {
    assert.match(html, new RegExp('id="' + id + '"[^>]* hidden aria-hidden="true" tabindex="-1"'));
  }
  assert.match(js, /el\.modeLibraryBtn\.hidden = !RELEASE_FEATURES\.library/);
  assert.match(js, /el\.modeSaveBtn\.hidden = !RELEASE_FEATURES\.saveGame/);
  assert.match(css, /body\.beta1-standard-only \.layout > :is\(\.left-panel\.card, \.right-panel\.card\)/);
  assert.match(css, /border-radius: var\(--veiga-winui-overlay-radius\) !important/);
});
