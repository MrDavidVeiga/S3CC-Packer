export function normalizeUiLanguage(language) {
  const value = String(language || "").trim().toLowerCase();
  return value === "pt" || value === "es" ? value : "en";
}

export function normalizeExportMode(mode) {
  return String(mode || "").trim().toLowerCase() === "compact" ? "compact" : "standard";
}

export function isUsableCcLink(value) {
  const url = String(value || "").trim().toLowerCase();
  return url.startsWith("https://") || url.startsWith("http://") || url.startsWith("www.");
}

export function summarizeCcLinksRows(rows, exportMode = "standard") {
  const list = Array.isArray(rows) ? rows : [];
  const compact = normalizeExportMode(exportMode) === "compact";
  const ready = list.filter(
    (row) =>
      row?.status === "matched" &&
      isUsableCcLink(row?.url) &&
      (!compact || String(row?.type || "").trim()),
  ).length;
  return {
    total: list.length,
    ready,
    pending: Math.max(0, list.length - ready),
  };
}

export function buildCcLinksExportPayload({
  destinationFolder = "",
  outputFile = "",
  masterFile = "",
  inputFile,
  format,
  exportMode = "standard",
  rows,
  language,
}) {
  return {
    destinationFolder,
    outputFile,
    masterFile,
    inputFile,
    format,
    exportMode: normalizeExportMode(exportMode),
    rows,
    language: normalizeUiLanguage(language),
  };
}
