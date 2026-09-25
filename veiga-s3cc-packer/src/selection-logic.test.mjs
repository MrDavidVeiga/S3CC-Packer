import test from "node:test";
import assert from "node:assert/strict";
import {
  applySelectionClick,
  initialSelectedItems,
  selectAllVisible,
  selectNoneVisible,
} from "./selection-logic.js";

test("selectedItems starts empty", () => {
  assert.deepEqual(initialSelectedItems(), []);
});

test("Shift+click uses only the visible list and preserves hidden selections", () => {
  const result = applySelectionClick({
    selectedItems: ["hidden"],
    visibleItems: [{ id: "a" }, { id: "b" }, { id: "c" }],
    id: "c",
    checked: true,
    shiftKey: true,
    selectionAnchorId: "a",
  });
  assert.deepEqual(result.selectedItems, ["hidden", "a", "b", "c"]);
  assert.equal(result.selectionAnchorId, "a");
});

test("Select All affects the filter + search visible result only", () => {
  const visibleAfterFilterAndSearch = [{ id: "b" }, { id: "d" }];
  assert.deepEqual(
    selectAllVisible(["hidden"], visibleAfterFilterAndSearch),
    ["hidden", "b", "d"],
  );
});

test("Select None affects the filter + search visible result only", () => {
  const visibleAfterFilterAndSearch = [{ id: "b" }, { id: "d" }];
  assert.deepEqual(
    selectNoneVisible(["hidden", "b", "d"], visibleAfterFilterAndSearch),
    ["hidden"],
  );
});
