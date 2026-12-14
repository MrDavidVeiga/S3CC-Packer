import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

const read = (relative) => readFileSync(new URL(relative, import.meta.url), "utf8");
const html = read("../index.html");
const css = read("./winui3-strict.css");

test("WinUI 3 geometry stylesheet loads after every previous CSS layer", () => {
  const head = html.slice(0, html.indexOf("</head>"));
  const cssLinks = [...head.matchAll(/<link\b[^>]*rel="stylesheet"[^>]*href="([^"]+)"/g)].map(x => x[1]);
  assert.ok(cssLinks.length, "No stylesheets in HTML");
  // winui3-strict.css loads after every earlier layer; only manager-parity.css
  // (the Manager "Recursos"/social parity overrides) is allowed to follow it.
  assert.equal(cssLinks.at(-1), "./src/manager-parity.css");
  assert.equal(cssLinks.at(-2), "./src/winui3-strict.css");
});

test("Microsoft ControlCornerRadius 4px, OverlayCornerRadius 8px, joined edges 0px", () => {
  for (const token of [
    "--veiga-winui-control-radius: 4px;",
    "--veiga-winui-overlay-radius: 8px;",
    "--veiga-winui-joined-radius: 0px;",
  ]) assert.ok(css.includes(token), "Missing " + token);
  assert.match(css, /body :is\(\s*\.list-card, \.manager-list-card, \.preview-card/);
  assert.match(css, /\.lang-menu, \.theme-flyout, \.content-filter-menu/);
  assert.match(css, /border-radius: var\(--veiga-winui-control-radius\) !important/);
  assert.match(css, /border-radius: var\(--veiga-winui-overlay-radius\) !important/);
});

test("navigation, themed controls, dialogs and WebView2 scrollbars retain Fluent semantics", () => {
  for (const className of [
    ".left-panel", ".right-panel", ".manager-list-card", ".preview-card",
    ".primary-btn", ".lang-menu", ".theme-flyout", ".confirm-modal",
    ".modal-overlay", ".resource-list", ".package-list", "#merger-source-list",
  ]) assert.ok(css.includes(className), "Missing selector " + className);
  assert.match(css, /scrollbar-width: auto/);
  assert.match(css, /width: 12px/);
  assert.match(css, /border-width: 2px/);
  assert.match(css, /border-width: 1px/);
  assert.match(css, /@media \(forced-colors: active\)/);
  assert.match(css, /@media \(prefers-reduced-motion: reduce\)/);
});

test("search box reserves room for magnifier and clear button", () => {
  // The Manager has no .fluent-search-box wrapper; its plain input padding
  // must not override the Packer search affordance in the last stylesheet.
  assert.match(css, /\.fluent-search-box > input\.text-input \{\s*padding-inline-start: 34px !important;\s*padding-inline-end: 32px !important;/);
  assert.match(css, /\.fluent-search-box::before \{ z-index: 1; \}/);
});

test("social footer is pinned to the sidebar bottom", () => {
  assert.match(css, /\.winui-social-footer \{\s*(?:\/\*[\s\S]*?\*\/\s*)?width: 100%; margin-top: auto;/);
});

test("small Manager operation popup precedes the larger results popup", () => {
  const app = read("./app.js");
  assert.ok(html.includes('id="operation-progress"'));
  assert.ok(html.includes('class="busy-dialog operation-dialog"'));
  assert.match(css, /\.operation-dialog \{[^}]*width: min\(92vw, 520px\)/);
  assert.match(app, /function syncOperationProgress/);
  // Large Library/Save results modal stays closed while busy.
  assert.match(app, /ownerIsOpen &&\s*!busy &&/);
});

test("sidebar bottom aligns with list box, footer never under sidebar", () => {
  // David 2026-12-11: base layout is build #52; only the sidebar height
  // changes, ending at the list box bottom. No footer extension under
  // the sidebar (the build #53 span was reverted).
  // Always reserved (not only with results) so the social row never moves.
  assert.match(css, /#packer-page > \.left-panel,\s*html\[data-theme-choice\] body\.release-v1 #packer-page:has\(#results-state:not\(\.hidden\)\) > \.left-panel \{\s*align-self: start;\s*height: calc\(100% - clamp\(18px, 1\.5vw, 26px\) - 43px\);/);
  assert.match(css, /:is\(#library-page, #save-page\) > \.left-panel \{\s*align-self: start;\s*height: calc\(100% - clamp\(18px, 1\.5vw, 26px\)\);/);
  assert.match(css, /@media \(max-width: 860px\) \{[\s\S]*#packer-page:has\(#results-state:not\(\.hidden\)\) > \.left-panel \{\s*height: calc\(100% - clamp\(18px, 1\.5vw, 26px\) - 83px\);/);
  assert.doesNotMatch(css, /#results-state > \.footer-actions \{[^}]*margin-left: calc\(-1/);
});

test("results modal fills its area with footer seated at modal bottom", () => {
  assert.match(css, /\.analysis-results-overlay \{\s*\/\*[\s\S]*?\*\/\s*top: 80px;\s*padding: 16px;\s*background: rgba\(0, 0, 0, \.72\);/);
  assert.match(css, /\.analysis-results-modal \{\s*width: 100%;\s*height: 100%;\s*max-width: none;\s*max-height: none;/);
  assert.match(css, /\.analysis-results-body > #results-state > \.footer-actions \{\s*width: calc\(100% - clamp\(185px, 24vw, 360px\) - clamp\(8px, 1\.1vw, 16px\)\);/);
});

test("audit divergences match Manager computed values", () => {
  assert.match(css, /:is\(\.preview-card, \.library-preview, \.aux-preview-card\) \{\s*border-color: rgba\(128,128,128,\.25\) !important;/);
  assert.match(css, /input\.text-input[^}]*height: 32px !important/);
  assert.match(css, /\*::-webkit-scrollbar-thumb \{\s*border-radius: 999px !important/);
  assert.match(css, /:is\(\.left-panel, \.sidebar\) \{\s*font-size: 12\.8px; line-height: 20px;/);
  assert.match(css, /\.winui-caption-buttons button \{\s*font-size: 14px !important; line-height: 20px !important;/);
  assert.match(css, /\.primary-btn \{\s*border-color: var\(--accent-dark-1\) !important;/);
  assert.match(css, /\.operation-dialog \{\s*min-height: 250px; justify-content: center; border-radius: 8px !important;/);
  assert.match(css, /#app-modal \{\s*background: var\(--winui-popup\) !important;/);
  assert.match(css, /\.list-card > \.list-header \{\s*grid-template-columns: 28px minmax\(0, 1fr\) auto;/);
  assert.ok(html.includes('id="package-list-header-package"'));
  assert.ok(html.includes('id="package-list-header-category"'));
});

test("scrollbar and analysis popup match the Splitter (David, 2026-12-13)", () => {
  const app = read("./app.js");
  const parity = read("./manager-parity.css");
  const commands = read("../src-tauri/src/commands.rs");
  const lib = read("../src-tauri/src/lib.rs");
  // Splitter scrollbar: 12px channel, 99px pill thumb, 4/2/1px borders.
  assert.match(parity, /#package-list[^{]*::-webkit-scrollbar \{\s*width: 12px;/s);
  assert.match(parity, /::-webkit-scrollbar-thumb \{[^}]*border-radius: 99px !important;[^}]*border: 4px solid transparent;[^}]*background: var\(--fluent-scrollbar-thumb\);/s);
  assert.match(parity, /::-webkit-scrollbar-thumb:hover \{[^}]*border-width: 2px;[^}]*background: var\(--fluent-scrollbar-thumb-hover\);/s);
  assert.match(parity, /::-webkit-scrollbar-thumb:active \{[^}]*border-width: 1px;[^}]*background: var\(--fluent-scrollbar-thumb-pressed\);/s);
  // Splitter popup structure: counter line + Cancel operation button.
  assert.ok(html.includes('id="operation-progress-count"'));
  assert.ok(html.includes('id="cancel-operation-btn"'));
  assert.match(parity, /\.operation-progress-count \{[^}]*font-size: 1\.2rem;[^}]*font-weight: 800;/s);
  assert.match(parity, /\.operation-cancel \{[^}]*justify-self: center;[^}]*min-width: 120px;/s);
  for (const label of ['cancelOperation: "Cancel"', 'cancelOperation: "Cancelar"', 'cancelOperation: "Cancelar"'])
    assert.ok(app.includes(label), label);
  assert.match(app, /invoke\("cancel_operation"\)/);
  assert.match(app, /cancelOperationBtn\?\.addEventListener\("click", cancelCurrentOperation\)/);
  // Backend really cancels: command registered and polled in the scans.
  assert.ok(lib.includes("commands::cancel_operation"));
  assert.match(commands, /pub fn cancel_operation\(\)/);
  assert.ok((commands.match(/check_cancelled\(\)\?/g) || []).length >= 8);
});
