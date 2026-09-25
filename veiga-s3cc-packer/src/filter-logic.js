export const CONTENT_FILTERS = [
  { value: "all", label: "All" },
  { value: "Hair", label: "Hair" },
  { value: "Facial Hair", label: "Facial Hair" },
  { value: "Eyebrows", label: "Eyebrows" },
  { value: "Body Hair", label: "Body Hair" },
  { value: "Clothes", label: "Clothes" },
  { value: "Shoes", label: "Shoes" },
  { value: "Accessories", label: "Accessories" },
  { value: "Makeup", label: "Makeup" },
  { value: "Eyes", label: "Eyes" },
  { value: "Skin Details", label: "Skin Details" },
  { value: "Tattoos", label: "Tattoos" },
  { value: "Teeth", label: "Teeth" },
  { value: "Face Parts", label: "Face Parts" },
  { value: "Pet Parts", label: "Pet Parts" },
  { value: "Pet Coats", label: "Pet Coats" },
  { value: "Pet Accessories", label: "Pet Accessories" },
  { value: "Other CASP", label: "Other CASP" },
  { value: "Sliders", label: "Sliders" },
  { value: "Skins", label: "Skins" },
  { value: "Comfort", label: "Comfort" },
  { value: "Surfaces", label: "Surfaces" },
  { value: "Storage", label: "Storage" },
  { value: "Appliances", label: "Appliances" },
  { value: "Electronics", label: "Electronics" },
  { value: "Plumbing", label: "Plumbing" },
  { value: "Lighting", label: "Lighting" },
  { value: "Decor", label: "Decor" },
  { value: "Entertainment", label: "Entertainment" },
  { value: "Kids", label: "Kids" },
  { value: "Vehicles", label: "Vehicles" },
  { value: "Pets", label: "Pets" },
  { value: "Show Stage", label: "Show Stage" },
  { value: "Resort", label: "Resort" },
  { value: "Debug", label: "Debug" },
  { value: "Other Objects", label: "Other Objects" },
  { value: "Doors & Arches", label: "Doors & Arches" },
  { value: "Windows", label: "Windows" },
  { value: "Fences & Gates", label: "Fences & Gates" },
  { value: "Stairs & Railings", label: "Stairs & Railings" },
  { value: "Columns", label: "Columns" },
  { value: "Foundations", label: "Foundations" },
  { value: "Walls", label: "Walls" },
  { value: "Floors", label: "Floors" },
  { value: "Ceilings", label: "Ceilings" },
  { value: "Roofs", label: "Roofs" },
  { value: "Fireplaces & Chimneys", label: "Fireplaces & Chimneys" },
  { value: "Plants & Rocks", label: "Plants & Rocks" },
  { value: "Terrain Paints", label: "Terrain Paints" },
  { value: "Terrain Tools", label: "Terrain Tools" },
  { value: "Pools & Fountains", label: "Pools & Fountains" },
  { value: "Elevators", label: "Elevators" },
  { value: "Rabbit Holes", label: "Rabbit Holes" },
  { value: "Building Shells", label: "Building Shells" },
  { value: "Landmarks", label: "Landmarks" },
  { value: "Blueprints", label: "Blueprints" },
  { value: "Resort Objects", label: "Resort Objects" },
  { value: "Other Build", label: "Other Build" },
];

const VALUES = CONTENT_FILTERS.filter((filter) => filter.value !== "all").map((filter) => filter.value);
const PRIORITY = VALUES;

export function primaryContentCategory(item) {
  const raw = Array.isArray(item?.contentCategories) ? item.contentCategories : [];
  for (const category of PRIORITY) {
    if (raw.includes(category)) return category;
  }
  const kind = item?.kind || item?.type || item?.resourceType || "";
  if (kind === "CASP") return "Other CASP";
  if (kind === "FACE") return "Sliders";
  if (kind === "SkinTone") return "Skins";
  if (kind === "OBJD") return "Other Objects";
  return null;
}

export function itemMatchesContentFilter(item, filterValue) {
  return filterValue === "all" || primaryContentCategory(item) === filterValue;
}

export function visibleItemsForFilter(items, filterValue) {
  return items.filter((item) => itemMatchesContentFilter(item, filterValue));
}

export function contentFilterCounts(items) {
  const counts = { all: items.length };
  for (const value of VALUES) counts[value] = 0;
  for (const item of items) {
    const category = primaryContentCategory(item);
    if (category) counts[category] = (counts[category] || 0) + 1;
  }
  return counts;
}

export function availableContentFilters(items) {
  const counts = contentFilterCounts(items);
  return CONTENT_FILTERS.filter((filter) => filter.value === "all" || counts[filter.value] > 0);
}
