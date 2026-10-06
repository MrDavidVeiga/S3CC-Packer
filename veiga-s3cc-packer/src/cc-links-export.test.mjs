import test from "node:test";
import assert from "node:assert/strict";
import {
  buildCcLinksExportPayload,
  isUsableCcLink,
  summarizeCcLinksRows,
} from "./cc-links-export.js";

test("HTML CC Links export carries language, mode, and explicit output path", () => {
  for (const language of ["en", "pt", "es"]) {
    const payload = buildCcLinksExportPayload({
      outputFile: "C:/Export/Test - CC Links.html",
      masterFile: "C:/Catalog/master.xlsx",
      inputFile: "C:/Input/Test.sim",
      format: "html",
      exportMode: "compact",
      rows: [],
      language,
    });
    assert.equal(payload.language, language);
    assert.equal(payload.exportMode, "compact");
    assert.equal(payload.outputFile, "C:/Export/Test - CC Links.html");
    assert.equal(payload.masterFile, "C:/Catalog/master.xlsx");
  }
});

test("unsupported language falls back to English and export mode to standard", () => {
  const payload = buildCcLinksExportPayload({
    outputFile: "C:/Export/Test.csv",
    masterFile: "C:/Catalog/master.csv",
    inputFile: "C:/Input/Test.sim",
    format: "csv",
    exportMode: "anything",
    rows: [],
    language: "fr",
  });
  assert.equal(payload.language, "en");
  assert.equal(payload.exportMode, "standard");
});

test("CC Links health counts only confirmed rows with usable URLs as ready", () => {
  const rows = [
    { status: "matched", url: "https://example.com/a", type: "Hair" },
    { status: "matched", url: "www.example.com/b", type: "" },
    { status: "possible", url: "https://example.com/c", type: "Hair" },
    { status: "matched", url: "", type: "Hair" },
    { status: "matched", url: "not a link", type: "Hair" },
    { status: "missing", url: "", type: "Hair" },
  ];
  assert.deepEqual(summarizeCcLinksRows(rows), {
    total: 6,
    ready: 2,
    pending: 4,
  });
  assert.deepEqual(summarizeCcLinksRows(rows, "compact"), {
    total: 6,
    ready: 1,
    pending: 5,
  });
  assert.equal(isUsableCcLink("HTTP://EXAMPLE.COM"), true);
  assert.equal(isUsableCcLink("ftp://example.com"), false);
});
