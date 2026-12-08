import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

const css = readFileSync(new URL("./splitter-parity.css", import.meta.url), "utf8");

test("main sidebar buttons use the Splitter CTA geometry", () => {
  assert.match(css, /#pick-file-btn,#pick-mods-btn,#pick-sims3pack-btn,#verify-btn/);
  assert.match(css, /min-height:52px;height:auto;padding:12px 14px/);
  assert.match(css, /font:600 14px\/20px var\(--fluent-body-font\)/);
});

test("results footer buttons use the Splitter action geometry", () => {
  assert.match(css, /min-height:36px/);
  assert.match(css, /padding:6px 8px/);
  assert.match(css, /font:600 13px\/20px var\(--fluent-body-font\)/);
});
