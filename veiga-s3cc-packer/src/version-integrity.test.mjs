import test from "node:test";
import assert from "node:assert/strict";
import {readFileSync} from "node:fs";

const read = path => readFileSync(new URL(path,import.meta.url),"utf8");
const desiredVersion="3.7.0";
test("Packer WinUI 3 beta reports the same 3.7.0 version throughout metadata",()=>{
  const pkg=JSON.parse(read("../package.json"));
  const lock=JSON.parse(read("../package-lock.json"));
  const tauri=JSON.parse(read("../src-tauri/tauri.conf.json"));
  const cargo=read("../src-tauri/Cargo.toml");
  const workspaceLock=read("../../Cargo.lock");
  const html=read("../index.html");
  assert.equal(pkg.version,desiredVersion);
  assert.equal(lock.version,desiredVersion);
  assert.equal(lock.packages[""].version,desiredVersion);
  assert.equal(tauri.version,desiredVersion);
  assert.match(cargo,/^version = "3\.7\.0"$/m);
  assert.match(workspaceLock,/name = "veiga-s3cc-packer"\r?\nversion = "3\.7\.0"/);
  assert.ok(html.includes("Veiga's S3CC Packer | v3.7.0"));
});
