import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

const read = (relative) => readFileSync(new URL(relative, import.meta.url), "utf8");
const html = read("../index.html");
const css = read("./winui3-strict.css");
const keyboard = read("./winui-keyboard.js");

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

test("Beta 2 exposes roving tab state and matching content panels before JS starts", () => {
  for (const [id, controls, selected, tabIndex] of [
    ["mode-standard-btn", "packer-page", "true", "0"],
    ["mode-library-btn", "library-page", "false", "-1"],
    ["mode-save-btn", "save-page", "false", "-1"],
  ]) {
    const markup = html.match(new RegExp('<button[^>]+id="' + id + '"[^>]*>'))?.[0];
    assert.ok(markup, "Missing mode tab " + id);
    for (const attribute of [
      'role="tab"',
      'aria-controls="' + controls + '"',
      'aria-selected="' + selected + '"',
      'tabindex="' + tabIndex + '"',
    ]) assert.ok(markup.includes(attribute), id + " missing " + attribute);
    assert.ok(html.includes('id="' + controls + '"'));
  }
  for (const kind of ["sim", "household", "householdLot", "lot"]) {
    const tab = html.match(new RegExp('<button[^>]+data-library-kind="' + kind + '"[^>]*>'))?.[0];
    assert.ok(tab?.includes('role="tab"'), "Library tab semantics missing: " + kind);
    assert.ok(tab?.includes('aria-selected='), "Library tab selection state missing: " + kind);
  }
  assert.match(keyboard, /new MutationObserver\(syncTabAttributes\)/);
  assert.match(keyboard, /selected\.focus\(\{preventScroll:true\}\)/);
});

test("narrow windows scroll only the mode tab strip, without hiding Language or Theme", () => {
  assert.match(css, /body\.release-v1 \.topbar-mode-switcher \{[\s\S]*?overflow-x: auto;/);
  assert.match(css, /body\.release-v1 \.topbar-mode-switcher > \.mode-btn \{[\s\S]*?white-space: nowrap;/);
  assert.match(css, /\.topbar :is\(\.language-switcher, \.theme-control\) \{\s*flex-shrink: 0;/);
  assert.match(css, /body\.release-v1 :is\([\s\S]*?#packer-page > \.right-panel,[\s\S]*?#save-page > \.right-panel[\s\S]*?\) \{\s*border-radius: var\(--veiga-winui-overlay-radius\) 0 0 0 !important;/);
});
