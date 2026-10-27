import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import vm from "node:vm";

// Regression test against the *actual* Packer app state and Save Game filter.
// This verifies the root cause of the runtime error shown in the Windows UI.
const source = readFileSync(new URL("./app.js", import.meta.url), "utf8");
function sliceBetween(a, b) {
  const from = source.indexOf(a);
  const to = source.indexOf(b, from);
  assert.ok(from >= 0 && to > from, `Missing Packer source section: ${a}`);
  return source.slice(from, to);
}
function initialState() {
  const declaration = sliceBetween("const state = {", "let ccLinksAutosaveTimer");
  return vm.runInNewContext(
    `const STORAGE_KEYS = {
      modsFolder: "mods", exportFolder: "export", ccLinksExportFolder: "links"
    };
    const localStorage = { getItem() { return null; } };
    const getSystemLanguage = () => "pt";
    const initialSelectedItems = () => [];
    ${declaration}
    state;`,
    {},
  );
}
function filteredSaves(state) {
  const snippet = sliceBetween("function currentSaveItems() {", "function renderSaves() {");
  return vm.runInNewContext(`${snippet}\ncurrentSaveItems();`, { state });
}

test("Save Game search is initialized before the first full render", () => {
  const state = initialState();
  assert.equal(state.saves.search, "");
  assert.equal(state.saves.loading, false);
  assert.equal(filteredSaves(state).length, 0);
});

test("Save Game search does not crash when a .sim is selected in Standard", () => {
  const state = initialState();
  state.selectedFile = "C:/Users/User/Documents/Electronic Arts/The Sims 3/SavedSims/Sim.sim";
  assert.doesNotThrow(() => filteredSaves(state));
});

test("Save Game search filters names and world metadata while preserving empty searches", () => {
  const state = initialState();
  state.saves.items = [
    { id: "a", name: "Sunset Valley", path: "C:/Saves/Sunset Valley.sims3", worldName: "Sunset Valley", householdName: "Test" },
    { id: "b", name: "Bridgeport", path: "C:/Saves/Bridgeport.sims3", worldName: "Bridgeport", householdName: "Another" },
  ];
  assert.equal(filteredSaves(state).length, 2);
  state.saves.search = "bridge";
  assert.deepEqual(Array.from(filteredSaves(state), item => item.id), ["b"]);
  state.saves.search = " ";
  assert.equal(filteredSaves(state).length, 2);
});
