import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

const app = readFileSync(new URL("./app.js", import.meta.url), "utf8");

test("render preserves scroll in every rebuilt list", () => {
  assert.match(app, /\[el\.packageList, el\.libraryGrid, el\.saveList, el\.ccLinksList\]/);
  assert.match(app, /node\.scrollTop = scrollTop/);
  assert.match(app, /node\.scrollLeft = scrollLeft/);
});

test("new result sets start at the top", () => {
  for (const node of ["packageList", "libraryGrid", "saveList", "ccLinksList"]) {
    assert.match(app, new RegExp(`el\\.${node}\\) el\\.${node}\\.scrollTop = 0`));
  }
});

test("theme and language changes do not move list scroll", () => {
  const theme = readFileSync(new URL("./winui-theme.js", import.meta.url), "utf8");
  assert.match(app, /scanLibrary\(\{ preserveScroll: true \}\)/);
  assert.match(theme, /focus\(\{ preventScroll: true \}\)/);
});
