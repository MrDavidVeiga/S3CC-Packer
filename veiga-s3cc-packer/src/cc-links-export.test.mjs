import test from "node:test";
import assert from "node:assert/strict";
import { buildCcLinksExportPayload } from "./cc-links-export.js";

test("HTML CC Links export carries the selected EN/PT/ES UI language", () => {
  for (const language of ["en", "pt", "es"]) {
    const payload = buildCcLinksExportPayload({
      destinationFolder: "C:/Export",
      inputFile: "C:/Input/Test.sim",
      format: "html",
      rows: [],
      language,
    });
    assert.equal(payload.language, language);
  }
});

test("unsupported UI language falls back to English", () => {
  const payload = buildCcLinksExportPayload({
    destinationFolder: "C:/Export",
    inputFile: "C:/Input/Test.sim",
    format: "html",
    rows: [],
    language: "fr",
  });
  assert.equal(payload.language, "en");
});
