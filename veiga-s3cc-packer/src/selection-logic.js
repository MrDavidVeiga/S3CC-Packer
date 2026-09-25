export function initialSelectedItems() {
  return [];
}

export function applySelectionClick({
  selectedItems,
  visibleItems,
  id,
  checked,
  shiftKey,
  selectionAnchorId,
}) {
  const visible = Array.isArray(visibleItems) ? visibleItems : [];
  const selected = new Set(selectedItems || []);
  const currentIndex = visible.findIndex((item) => item.id === id);
  const anchorIndex = selectionAnchorId
    ? visible.findIndex((item) => item.id === selectionAnchorId)
    : -1;

  if (shiftKey && currentIndex >= 0 && anchorIndex >= 0) {
    const start = Math.min(currentIndex, anchorIndex);
    const end = Math.max(currentIndex, anchorIndex);
    for (const item of visible.slice(start, end + 1)) {
      if (checked) selected.add(item.id);
      else selected.delete(item.id);
    }
    return {
      selectedItems: [...selected],
      selectionAnchorId,
    };
  }

  if (checked) selected.add(id);
  else selected.delete(id);

  return {
    selectedItems: [...selected],
    selectionAnchorId: id,
  };
}

export function selectAllVisible(selectedItems, visibleItems) {
  const selected = new Set(selectedItems || []);
  for (const item of visibleItems || []) selected.add(item.id);
  return [...selected];
}

export function selectNoneVisible(selectedItems, visibleItems) {
  const visibleIds = new Set((visibleItems || []).map((item) => item.id));
  return (selectedItems || []).filter((id) => !visibleIds.has(id));
}
