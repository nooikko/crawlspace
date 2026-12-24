/** Mirrors KIND_RGB in src-tauri/src/treemap.rs. */
export const KINDS = [
  { name: "Other", color: "#7b8394" },
  { name: "Video", color: "#4d6fb3" },
  { name: "Images", color: "#4f9a8b" },
  { name: "Audio", color: "#8b6bb5" },
  { name: "Archives & disk images", color: "#c9a24b" },
  { name: "Code & text", color: "#6e9f5a" },
  { name: "Documents", color: "#c77d8e" },
  { name: "Apps & libraries", color: "#a9524a" },
  { name: "Data & databases", color: "#5e8fa8" },
];
export const DIR_COLOR = "#6a707e";

export function kindColor(kind: number, isDir = false): string {
  return isDir ? DIR_COLOR : (KINDS[kind]?.color ?? DIR_COLOR);
}
