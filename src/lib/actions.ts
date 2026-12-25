import { listen } from "@tauri-apps/api/event";
import { invoke } from "@tauri-apps/api/core";
import { ask, open } from "@tauri-apps/plugin-dialog";
import { api, type NodeInfo, type Progress, type Reclaim, type ScanSummary } from "./api";
import { app, attempt, showToast } from "./state.svelte";
import { bytes, freed } from "./format";

let devView: string | null = null;
/** Where the user was when a scan started, to return there if the same folder is scanned again. */
let resume: { root: string; focus: string; selected: string } | null = null;

export async function init() {
  // Listen first, so a scan can't finish unheard.
  await Promise.all([
    listen<Progress>("scan-progress", (e) => {
      if (app.phase === "scanning") app.progress = e.payload;
    }),
    listen<ScanSummary>("scan-done", async (e) => {
      app.summary = e.payload;
      try {
        await loadTree();
      } catch (err) {
        // What was on screen belongs to the previous tree, so don't go back to it.
        app.summary = app.focus = app.selected = null;
        app.error = `The scan finished, but its results couldn't be loaded: ${err}`;
        app.phase = "idle";
        return;
      }
      app.phase = "ready";
      if (devView) app.view = devView as typeof app.view;
      devView = null;
    }),
    listen("scan-cancelled", backToResults),
  ]);

  await attempt(refreshSystem);
  // Drives come and go, and Full Disk Access is granted in another app.
  window.addEventListener("focus", () => refreshSystem().catch(() => {}));

  const [auto, view, theme] = await invoke<[string | null, string | null, string | null]>("dev_autostart");
  devView = view;
  if (theme) document.documentElement.dataset.theme = theme;
  if (auto) startScan(auto);
}

async function refreshSystem() {
  const [places, fda] = await Promise.all([api.places(), api.hasFullDiskAccess()]);
  app.places = places;
  app.home = places.find((p) => p.label === "Home")?.path ?? "";
  app.fullDiskAccess = fda;
}

/** Leave the scanning screen without a new tree. */
function backToResults() {
  app.phase = app.summary ? "ready" : "idle";
  app.progress = null;
}

async function loadTree() {
  const root = await api.nodeInfo(0);
  const from = resume?.root === app.summary?.root ? resume : null;
  resume = null;
  const find = async (path: string | undefined) => {
    const id = path ? await api.findPath(path) : null;
    return id === null ? root : await api.nodeInfo(id);
  };
  const [focus, selected] = await Promise.all([find(from?.focus), find(from?.selected)]);
  app.focus = focus;
  app.selected = selected;
  app.revealRequest = null;
  app.hovered = null;
  if (!from) {
    app.highlight = { kind: null, ext: null };
    app.view = "explorer";
  }
  await loadInsights();
  app.version++;
}

async function loadInsights() {
  const report = await attempt(api.insights);
  // The old ones hold ids that may mean something else by now.
  app.insights = report?.items ?? [];
  app.insightTotals = report?.groups ?? {};
}

export async function startScan(path: string) {
  if (app.phase === "scanning") return;
  app.error = null;
  app.progress = null;
  app.stopping = false;
  app.scanTarget = path;
  // Before the call: a small folder can be done by the time it returns.
  app.phase = "scanning";
  try {
    resume = null;
    if (app.summary && app.focus && app.selected) {
      const [focus, selected] = await api.paths([app.focus.id, app.selected.id]);
      resume = { root: app.summary.root, focus, selected };
    }
    await api.startScan(path);
    // Stopped before there was a scan to stop.
    if (app.stopping) await cancelScan();
  } catch (e) {
    backToResults();
    if (app.summary) showToast(String(e), "error");
    else app.error = String(e);
  }
}

export async function chooseFolder() {
  const dir = await attempt(() => open({ directory: true, multiple: false, defaultPath: app.home || undefined }));
  if (typeof dir === "string") await startScan(dir);
}

export async function cancelScan() {
  app.stopping = true;
  await attempt(async () => {
    try {
      await api.cancelScan();
    } catch (e) {
      app.stopping = false;
      throw e;
    }
  });
}

export async function reveal(id: number) {
  await attempt(() => api.reveal(id));
}

export async function openFullDiskAccess() {
  await attempt(api.openFullDiskAccess);
}

export async function copyPath(node: NodeInfo) {
  await attempt(async () => {
    await api.copyPath(node.id);
    showToast("Path copied");
  });
}

/** `at` is when the answer came in. */
let estimate: { key: string; at: number; result: Promise<Reclaim | null> } | null = null;

/** What deleting this frees. The status bar and the Trash dialog ask about the same item, so share the answer. */
export function reclaimable(id: number): Promise<Reclaim | null> {
  const key = `${app.version}:${id}`;
  if (estimate?.key !== key || Date.now() - estimate.at > 30_000) {
    const next = { key, at: Infinity, result: api.reclaimable(id).catch(() => null) };
    next.result.then(() => (next.at = Date.now()));
    estimate = next;
  }
  return estimate.result;
}

let trashing = false;

export async function trashNode(node: NodeInfo) {
  // Checking the space can take a few seconds, long enough to ask twice.
  if (node.id === 0 || trashing) return;
  trashing = true;
  await attempt(async () => {
    const path = await api.nodePath(node.id);
    if (/\/\.Trash(es)?(\/|$)/.test(path)) {
      showToast("This is already in the Trash. Empty the Trash in Finder to get the space back.");
      return;
    }
    const slow = setTimeout(() => showToast("Checking how much space this frees…"), 400);
    // A huge folder can take a minute, too long to hold up the question.
    const giveUp = new Promise<null>((done) => setTimeout(() => done(null), 6000));
    const space = await Promise.race([reclaimable(node.id), giveUp]);
    clearTimeout(slow);
    const ok = await ask(
      `${path}\n\n${spaceNote(node, space)} Until you empty the Trash, you can restore it from there.`,
      {
        title: `Move “${node.name}” to the Trash?`,
        kind: "warning",
        okLabel: "Move to Trash",
        cancelLabel: "Cancel",
      },
    );
    if (!ok) return;
    const dirs = await api.trash(node.id, path);
    showToast(`Moved “${node.name}” to the Trash`);
    await afterTrash(path, dirs);
  });
  trashing = false;
}

function spaceNote(node: NodeInfo, space: Reclaim | null): string {
  const shared = "Copies and hard links can share their space with files that stay.";
  if (!space) return `You get up to ${bytes(node.size)} back when you empty the Trash. ${shared}`;
  if (!space.max && node.size) return `This frees no space. ${shared}`;
  const text = `You get ${freed(space)} back when you empty the Trash.`;
  return freed(space) === bytes(node.size) ? text : `${text} ${shared}`;
}

/** Refresh everything that might include the removed item. */
async function afterTrash(path: string, dirs: number) {
  // By path, since a rescan may have renumbered everything while Finder was busy.
  const survivor = async (n: NodeInfo) => {
    const p = await api.nodePath(n.id);
    const gone = p === path || p.startsWith(`${path}/`);
    return api.nodeInfo(gone ? ((await api.findPath(path.slice(0, path.lastIndexOf("/")) || "/")) ?? 0) : n.id);
  };
  const { selected, focus } = app;
  const [nextSelected, nextFocus] = await Promise.all([selected && survivor(selected), focus && survivor(focus)]);
  // Unless the user moved on in the meantime.
  if (app.selected === selected) app.selected = nextSelected;
  if (app.focus === focus) app.focus = nextFocus;
  const root = await api.nodeInfo(0);
  if (app.summary) app.summary = { ...app.summary, bytes: root.size, files: root.files, dirs: app.summary.dirs - dirs };
  await loadInsights();
  app.version++;
}

let focuses = 0;
export async function focusNode(id: number) {
  const my = ++focuses;
  await attempt(async () => {
    const n = await api.nodeInfo(id);
    const dir = n.isDir ? n : await api.nodeInfo(n.parent);
    if (my === focuses) app.focus = dir;
  });
}
