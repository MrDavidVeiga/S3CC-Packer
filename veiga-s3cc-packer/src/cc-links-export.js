export function normalizeUiLanguage(language) {
  const value = String(language || "").trim().toLowerCase();
  return value === "pt" || value === "es" ? value : "en";
}

export function buildCcLinksExportPayload({
  destinationFolder,
  inputFile,
  format,
  rows,
  language,
}) {
  return {
    destinationFolder,
    inputFile,
    format,
    rows,
    language: normalizeUiLanguage(language),
  };
}
