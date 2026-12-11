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
  assert.equal(cssLinks.at(-1), "./src/winui3-strict.css");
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
  assert.match(css, /#packer-page:has\(#results-state:not\(\.hidden\)\) > \.left-panel \{\s*align-self: start;\s*height: calc\(100% - clamp\(18px, 1\.5vw, 26px\) - 42px\);/);
  assert.match(css, /@media \(max-width: 860px\) \{[\s\S]*height: calc\(100% - clamp\(18px, 1\.5vw, 26px\) - 82px\);/);
  assert.doesNotMatch(css, /#results-state > \.footer-actions \{[^}]*margin-left: calc\(-1/);
});

test("results modal fills its area with footer seated at modal bottom", () => {
  assert.match(css, /\.analysis-results-overlay \{\s*\/\*[\s\S]*?\*\/\s*top: 80px;\s*padding: 16px;\s*background: rgba\(0, 0, 0, \.72\);/);
  assert.match(css, /\.analysis-results-modal \{\s*width: 100%;\s*height: 100%;\s*max-width: none;\s*max-height: none;/);
  assert.match(css, /\.analysis-results-body > #results-state > \.footer-actions \{\s*width: calc\(100% - clamp\(185px, 24vw, 360px\) - clamp\(8px, 1\.1vw, 16px\)\);/);
});
