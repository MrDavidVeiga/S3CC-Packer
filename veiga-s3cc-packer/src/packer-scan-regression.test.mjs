import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import vm from "node:vm";

const source = readFileSync(new URL("./app.js", import.meta.url), "utf8");
function extract(begin, end) {
  const i=source.indexOf(begin), j=source.indexOf(end,i+begin.length);
  assert.ok(i>=0 && j>i, `Missing function section ${begin}`);
  return source.slice(i,j);
}
const actualScanHandlers = extract("function preferredSims3RootHint() {", "function localizedValue(");
const actualSimFileHandler = extract("async function validateAndSetInput(path) {", "async function pickInputFile() {");

function runner(options={}) {
  const records=new Map();
  const calls=[];
  const state={
    lang:"pt", selectedFile:"", modsFolder: options.modsFolder || "",
    sims3Sources:{rootFolder:options.discoveredRoot || ""},
    library:{items:[],kind:"sim",selectedId:"",loading:false,loaded:false},
    saves:{items:[],selectedId:"",search:"",loading:false,loaded:false},
  };
  const store = {
    getItem(key) {return records.get(key) || null;},
    setItem(key,value) {records.set(key,String(value));},
  };
  const warnings=[];
  const context={
    state,localStorage:store,
    STORAGE_KEYS:{gameRoot:"packer.gameRoot"},
    t:key=>key,
    render:()=>{calls.push(["render"]);},
    clearResults:()=>{},
    showConfirm:async()=>options.allowPick !== false,
    open:async()=>options.chosenRoot || null,
    showWarning:async message=>{warnings.push(String(message));},
    showError:async message=>{warnings.push(String(message));},
    console,
    invoke:async (command,args) => {
      calls.push([command,args]);
      if(["scan_library","scan_save_games"].includes(command) && options.requireRoot && !store.getItem("packer.gameRoot")) {
        throw "SIMS3_ROOT_NOT_FOUND: game root missing";
      }
      if(command==="detect_sims3_sources")return {rootFolder:options.chosenRoot || ""};
      if(command==="scan_library")return {items:options.libraryItems || []};
      if(command==="scan_save_games")return {items:options.saveItems || []};
      if(command==="validate_standard_input")return {path:args.path,kind:"file"};
      throw new Error(`Unexpected command ${command}`);
    },
    initializeSims3Sources:async()=>{calls.push(["initializeSims3Sources"]);},
  };
  const funcs=vm.runInNewContext(
    `${actualScanHandlers}\n${actualSimFileHandler}\n({scanLibrary,scanSaveGames,validateAndSetInput,preferredSims3RootHint})`,
    context
  );
  return {state,store,calls,warnings,...funcs};
}

test("Library scan uses the existing Mods folder, selects first Sim and marks load complete",async()=>{
  const x=runner({modsFolder:"C:/Users/Tester/Documents/Electronic Arts/The Sims 3/Mods",libraryItems:[
    {id:"one",name:"One",kind:"sim"},{id:"two",name:"Two",kind:"household"}
  ]});
  await x.scanLibrary();
  const cmd=x.calls.find(([name])=>name==="scan_library");
  assert.equal(cmd[1].lang,"pt");
  assert.match(cmd[1].rootHint,/Mods$/);
  assert.equal(x.state.library.selectedId,"one");
  assert.equal(x.state.library.items.length,2);
  assert.equal(x.state.library.loading,false);
  assert.equal(x.state.library.loaded,true);
});

test("Save Game scan loads real command results without throwing on initial empty state",async()=>{
  const x=runner({saveItems:[{id:"s1",name:"Sunset Valley"},{id:"s2",name:"Bridgeport"}]});
  await x.scanSaveGames();
  assert.equal(x.state.saves.selectedId,"s1");
  assert.equal(x.state.saves.items.length,2);
  assert.equal(x.state.saves.loading,false);
  assert.equal(x.state.saves.loaded,true);
});

test("Missing Documents folder offers a one-time manual The Sims 3 root and retries",async()=>{
  const root="D:/OneDrive/Documents/Electronic Arts/The Sims 3";
  const x=runner({requireRoot:true, chosenRoot:root,libraryItems:[{id:"sim",kind:"sim"}]});
  await x.scanLibrary();
  assert.equal(x.store.getItem("packer.gameRoot"),root);
  assert.equal(x.state.library.items.length,1);
  assert.equal(x.calls.filter(([name])=>name==="scan_library").length,2);
  assert.equal(x.calls.filter(([name])=>name==="detect_sims3_sources").length,1);
  assert.equal(x.state.library.loaded,true);
});

test("Cancelling manual folder selection finishes safely and does not show a phantom library",async()=>{
  const x=runner({requireRoot:true,allowPick:false});
  await x.scanSaveGames();
  assert.equal(x.state.saves.loaded,true);
  assert.equal(x.state.saves.loading,false);
  assert.equal(x.state.saves.items.length,0);
  assert.equal(x.warnings.length,0);
});

test(".sim file selection stays compatible with stable validate_standard_input command",async()=>{
  const x=runner();
  const filename="C:/Users/Tester/Documents/Electronic Arts/The Sims 3/SavedSims/One.sim";
  assert.equal(await x.validateAndSetInput(filename),true);
  assert.equal(x.state.selectedFile,filename);
  assert.deepEqual(x.calls.filter(([name])=>name==="validate_standard_input").map(x=>x[1].path),[filename]);
});
