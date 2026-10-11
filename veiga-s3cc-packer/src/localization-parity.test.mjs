import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync, existsSync } from "node:fs";
import vm from "node:vm";

const app=readFileSync(new URL("./app.js",import.meta.url),"utf8");
const page=readFileSync(new URL("../index.html",import.meta.url),"utf8");
const theme=readFileSync(new URL("./winui-theme.js",import.meta.url),"utf8");
const begin=app.indexOf("const I18N = {");
const end=app.indexOf("const FILTER_LABELS = {",begin);
assert.ok(begin>=0&&end>begin,"Packer locale dictionary not found");
const literal=app.slice(begin,end).replace(/^const I18N = /,"").trim().replace(/;\s*$/,"");
const words=vm.runInNewContext("("+literal+")");

test("PT, EN, ES provide exactly the same translation keys",()=>{
  const english=Object.keys(words.en).sort();
  for(const lang of ["pt","es"]){
    assert.deepEqual(Object.keys(words[lang]).sort(),english,lang);
  }
  for(const lang of ["en","pt","es"]){
    for(const [key,value] of Object.entries(words[lang])){
      if(key==="languageName")continue;
      assert.equal(typeof value,"string",lang+":"+key);
      assert.ok(value.trim().length>0,lang+":"+key+" is empty");
    }
  }
});

test("Common captions, Packer terms and selected-count grammar are localized",()=>{
  assert.equal(words.en.clear,"Clear List");
  assert.equal(words.pt.clear,"Limpar Lista");
  assert.equal(words.es.clear,"Limpiar lista");
  assert.equal(words.pt.preview,"Pré-visualização");
  assert.equal(words.pt.ccLinksPreview,"Pré-visualização");
  assert.ok(!/\b(?:thumb|collab|Missing CC Links)\b/i.test(words.pt.previewEmpty+" "+words.pt.ccLinksMarkCollab+" "+words.pt.ccLinksMissingGenerated));
  assert.ok(!/\b(?:thumb|collab|Missing CC Links)\b/i.test(words.es.previewEmpty+" "+words.es.ccLinksMarkCollab+" "+words.es.ccLinksMissingGenerated));
  assert.match(app,/state\.selectedItems\.length === 1 \? "selectedOne" : "selected"/);
  for(const lang of ["en","pt","es"])assert.ok(words[lang].selectedOne);
});

test("Custom WinUI titlebar matches Manager's 16px app-icon treatment",()=>{
  assert.match(page,/<img class="winui-app-icon" src="\.\/src-tauri\/icons\/icon\.png"/);
  assert.ok(existsSync(new URL("../src-tauri/icons/icon.png",import.meta.url)));
  assert.match(theme,/const captionLabels = \{/);
  for(const lang of ["en","pt","es"])assert.match(theme,new RegExp("^  "+lang+": \\{minimize:","m"));
  assert.match(theme,/document\.documentElement\.lang=lang/);
});

test("WinUI Light uses Manager foreground tokens instead of Packer's adaptive override",()=>{
  assert.doesNotMatch(theme,/function accentForeground\s*\(/);
  assert.doesNotMatch(theme,/style\.setProperty\(["']--fluent-accent-foreground/);
  assert.match(theme,/style\.removeProperty\(["']--fluent-accent-foreground["']\)/);
  const tokens=readFileSync(new URL("./ui/fluent/tokens.css",import.meta.url),"utf8");
  const controls=readFileSync(new URL("./ui/fluent/controls.css",import.meta.url),"utf8");
  assert.match(tokens,/--fluent-accent-foreground:\s*#ffffff;/);
  assert.match(controls,/\.primary-btn\s*\{\s*background:\s*var\(--fluent-accent-fill\);\s*color:\s*var\(--fluent-accent-foreground\);/);
});

test("Drag target has localized instructions and preserves native Tauri drop handling",()=>{
  assert.equal(words.en.dropHint,"Drag your files here");
  assert.equal(words.pt.dropHint,"Arraste seus arquivos aqui");
  assert.equal(words.es.dropHint,"Arrastra tus archivos aquí");
  assert.match(page,/<div class="control-block drag-zone" id="file-drop-zone">/);
  assert.match(page,/<div id="drop-hint" class="drop-hint" role="note">/);
  assert.match(page,/class="drop-hint-icon"/);
  assert.match(page,/class="drop-hint-formats"/);
  assert.match(app,/el\.dropHint\.querySelector\("\.drop-hint-title"\)\.textContent = t\("dropHint"\)/);
  assert.match(app,/appWindow\.onDragDropEvent\(/);
  assert.match(app,/validateAndSetInput\(filePath\)/);
});

test("Rust verification status messages remain localized in English, Portuguese and Spanish",()=>{
  const rust=readFileSync(new URL("../src-tauri/src/commands.rs",import.meta.url),"utf8");
  const expected=[
    ["Reading the selected Sim or Lot...","progressReadSelection"],
    ["Scanning Mods/Packages...","progressScanMods"],
    ["Scanning Downloads...","progressScanDownloads"],
    ["Scanning DCBackup...","progressScanDCBackup"],
    ["Scanning DCCache...","progressScanDCCache"],
    ["Reading SavedSim dependency group...","progressReadSavedSim"],
    ["Collecting usage contexts...","progressCollectUsage"],
    ["No compatible resources were found in the selected file.","progressNoCompatible"],
    ["Done.","progressDone"],
  ];
  for(const [message,key] of expected){
    assert.ok(rust.includes(JSON.stringify(message)),"Rust event missing: "+message);
    assert.ok(app.includes(JSON.stringify(message)+": "+JSON.stringify(key)),"Unmapped Rust event: "+message);
    for(const lang of ["en","pt","es"]){
      assert.equal(typeof words[lang][key],"string",lang+" missing "+key);
      assert.ok(words[lang][key].trim(),lang+" has empty "+key);
    }
    if(key!=="progressScanMods"&&key!=="progressScanDownloads"&&
       key!=="progressScanDCBackup"&&key!=="progressScanDCCache"){
      assert.notEqual(words.en[key],words.pt[key],"PT untranslated "+key);
      assert.notEqual(words.en[key],words.es[key],"ES untranslated "+key);
    }
  }
  assert.match(app,/function localizedVerifyProgressMessage\(message\)/);
  assert.match(app,/state\.verifyMessage \? localizedVerifyProgressMessage\(state\.verifyMessage\)/);
  assert.equal((app.match(/localizedVerifyProgressMessage\(state\.verifyMessage\)/g)||[]).length,2);
});

test("Missing Sims 3 root tooltip uses the active UI language",()=>{
  const rust=readFileSync(new URL("../src-tauri/src/game_paths.rs",import.meta.url),"utf8");
  assert.match(rust,/SIMS3_ROOT_NOT_FOUND:/);
  assert.match(app,/function localizedSims3SourceHint\(message\)/);
  assert.match(app,/raw\.startsWith\("SIMS3_ROOT_NOT_FOUND:"\)/);
  assert.match(app,/el\.pickSims3PackBtn\.title = localizedSims3SourceHint\(state\.sims3Sources\.message\)/);
  for(const lang of ["en","pt","es"])assert.ok(words[lang].chooseGameFolderPrompt);
});
