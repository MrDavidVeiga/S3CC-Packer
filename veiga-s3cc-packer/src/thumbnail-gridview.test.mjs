import test from "node:test";
import assert from "node:assert/strict";
import {readFileSync} from "node:fs";
const base=new URL(".",import.meta.url);
const css=readFileSync(new URL("./ui/fluent/thumbnail-items.css",base),"utf8");
const html=readFileSync(new URL("../index.html",base),"utf8");
const app=readFileSync(new URL("./app.js",base),"utf8");
const keyboard=readFileSync(new URL("./winui-keyboard.js",base),"utf8");
test("Thumbnail UI imports WinUI ItemsView/GridView styling after legacy CSS",()=>{
  assert.match(html,/src\/ui\/fluent\/thumbnail-items\.css/);
  assert.match(css,/--winui-card-fill-alt/);
  assert.match(css,/--fluent-radius-control/);
  assert.match(css,/--fluent-focus-outer/);
  assert.match(css,/--fluent-accent-foreground/);
  assert.match(css,/object-fit:contain/);
  assert.doesNotMatch(css,/#(?:9acd3f|7fad2d|618422|435c17)|rgba?\(\s*96\s*,\s*132\s*,\s*34/i);
});
test("Selection glyph is exclusive to truly selectable thumbnails",()=>{
  assert.match(css,/\.winui-thumb-item\[aria-selected="true"\]::before/);
  assert.match(css,/\.winui-thumb-item\[aria-selected="true"\]::after/);
  assert.doesNotMatch(css,/\.preview-thumb-wrap::(?:before|after)/);
  assert.match(css,/forced-colors:active/);
});
test("Library and Save use single-select listbox options without replacing click behavior",()=>{
  assert.equal((html.match(/class="library-grid winui-thumb-collection" role="listbox"/g)||[]).length,2);
  assert.match(app,/role", "option"/);
  assert.match(app,/aria-selected", String\(item\.id === state\.library\.selectedId\)/);
  assert.match(app,/aria-selected", String\(item\.id === state\.saves\.selectedId\)/);
  assert.doesNotMatch(app,/bindThumbnailCollectionKeyboard/);
  assert.match(keyboard,/const chosen=cards\[next\]/);
  assert.match(keyboard,/chosen\?\.click\(\)/);
  assert.match(app,/scrollTop = scrollTop/);
  assert.match(app,/focus\(\{ preventScroll: true \}\)/);
});

test("Only preview images reveal source files in Standard, Library and Save",()=>{
  const style=readFileSync(new URL("./winui-layout-recovery.css",base),"utf8");
  assert.doesNotMatch(app,/el\.previewCard\.addEventListener\("click"/);
  assert.doesNotMatch(app,/el\.libraryPreview\?\.addEventListener\("click"/);
  for(const name of ["previewThumb","libraryPreviewThumb","savePreviewThumb"]){
    assert.match(app,new RegExp("el\\."+name+"\\??\\.addEventListener\\(\\\"click\\\""));
  }
  assert.match(style,/\/\* Only the preview IMG is an affordance\./);
  assert.match(style,/\.reveal-source:hover/);
  assert.match(app,/el\.previewCard\?\.classList\.remove\("clickable"\)/);
  assert.match(app,/el\.libraryPreview\.classList\.remove\("clickable"\)/);
});
