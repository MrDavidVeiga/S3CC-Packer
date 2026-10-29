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
const linuxI686 = read("../../.github/workflows/packer-beta2-linux-i686-ci.yml");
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
  // Beta 2 inherits the full Fluent/WinUI shell from the published Beta 1.
  assert.ok(html.includes("winui-window-title"));
  assert.ok(html.includes("data-tauri-drag-region>" + title + "</span>"));
});

test("Both betas are separately identified for builds and manual releases", () => {
  const beta = currentBeta();
  assert.ok(portable.includes("v3.1.0-Beta" + beta));
  const nativeTargets = (portable.match(/artifact_name: S3CC-Packer-v3\.1\.0-Beta[12]-/g) || []).length;
  if (beta === 2) {
    // The eight targets are split into seven native host runners and one
    // native Debian i386 container to avoid mixed amd64/i386 WebKitGTK.
    assert.equal(nativeTargets, 7);
    assert.match(linuxI686, /name: S3CC-Packer-v3\.1\.0-Beta2-S3CC-Packer-Linux-x86/);
    assert.match(linuxI686, /ELF 32-bit/);
    assert.doesNotMatch(portable, /artifact_name:.*Linux-x86/);
  } else {
    assert.equal(nativeTargets, 8);
  }
  assert.ok(publish.includes("tagName: app-v__VERSION__-beta" + beta));
  assert.ok(publish.includes("Beta " + beta));
  assert.ok(changelog.includes("[3.1.0 Beta " + beta + "]"));
  assert.ok(releasePolicy.includes("beta/v3.1.0-beta1"));
  assert.ok(releasePolicy.includes("beta/v3.1.0-beta2"));
});

test("Full-featured Beta 2 keeps Library, Save Game and CC Links navigation", () => {
  assert.equal(currentBeta(), 2);
  assert.match(html, /id="mode-library-btn"/);
  assert.match(html, /id="mode-save-btn"/);
  assert.match(html, /id="cc-links-btn"/);
  assert.doesNotMatch(html, /beta1-standard-only/);
  assert.match(releasePolicy, /Beta 2.*Standard.*Library.*Save Game.*CC Links/s);
});
