import { listen } from "@tauri-apps/api/event";
import { invoke } from "@tauri-apps/api/core";
import { ask, open } from "@tauri-apps/plugin-dialog";
import { api, type NodeInfo, type Progress, type ScanSummary } from "./api";
import { app, showToast } from "./state.svelte";
import { bytes } from "./format";

let devView: string | null = null;

export async function init() {
  const [places, fda] = await Promise.all([api.places(), api.hasFullDiskAccess()]);
  app.places = places;
  app.home = places.find((p) => p.label === "Home")?.path ?? "";
  app.fullDiskAccess = fda;

  await listen<Progress>("scan-progress", (e) => {
    if (app.phase === "scanning") app.progress = e.payload;
  });
  await listen<ScanSummary>("scan-done", async (e) => {
    app.summary = e.payload;
    await loadTree();
    app.phase = "ready";
    if (devView) app.view = devView as typeof app.view;
  });
  const [auto, view, theme] = await invoke<[string | null, string | null, string | null]>("dev_autostart");
  devView = view;
  if (theme) document.documentElement.dataset.theme = theme;
  if (auto) startScan(auto);

  await listen("scan-cancelled", () => {
    app.phase = app.summary ? "ready" : "idle";
    app.progress = null;
  });
}

async function loadTree() {
  const root = await api.nodeInfo(0);
  app.focus = root;
  app.selected = root;
  app.highlight = { kind: null, ext: null };
  app.view = "explorer";
  app.version++;
  app.insights = await api.insights();
}

export async function startScan(path: string) {
  app.error = null;
  app.progress = null;
  app.scanTarget = path;
  try {
    await api.startScan(path);
    app.phase = "scanning";
  } catch (e) {
    app.error = String(e);
  }
}

export async function chooseFolder() {
  const dir = await open({ directory: true, multiple: false, defaultPath: app.home || undefined });
  if (typeof dir === "string") await startScan(dir);
}

export async function cancelScan() {
  await api.cancelScan();
}

export async function reveal(node: NodeInfo) {
  await api.reveal(node.id);
}

export async function copyPath(node: NodeInfo) {
  const p = await api.nodePath(node.id);
  await navigator.clipboard.writeText(p);
  showToast("Path copied");
}

export async function trashNode(node: NodeInfo) {
  if (node.id === 0) return;
  const path = await api.nodePath(node.id);
  const ok = await ask(`${path}\n\nThis frees about ${bytes(node.size)}. You can restore it from the Trash.`, {
    title: `Move “${node.name}” to the Trash?`,
    kind: "warning",
    okLabel: "Move to Trash",
    cancelLabel: "Cancel",
  });
  if (!ok) return;
  try {
    await api.trash(node.id);
  } catch (e) {
    showToast(String(e), "error");
    return;
  }
  showToast(`Moved “${node.name}” to the Trash`);
  // Refresh everything that might include the removed item.
  if (app.selected && app.selected.id >= node.id && app.selected.id < node.end) {
    app.selected = await api.nodeInfo(node.parent);
  }
  if (app.focus && app.focus.id >= node.id && app.focus.id < node.end) {
    app.focus = await api.nodeInfo(node.parent);
  } else if (app.focus) {
    app.focus = await api.nodeInfo(app.focus.id);
  }
  if (app.summary) app.summary = { ...app.summary, bytes: (await api.nodeInfo(0)).size };
  app.insights = await api.insights();
  app.version++;
}

export async function focusNode(id: number) {
  const n = await api.nodeInfo(id);
  app.focus = n.isDir ? n : await api.nodeInfo(n.parent);
}
