import type { NodeInfo, Place, Progress, ScanSummary, Insight } from "./api";

export type View = "explorer" | "apps" | "hidden" | "largest" | "insight";

export interface Highlight {
  kind: number | null;
  ext: string | null;
}

class AppState {
  phase = $state<"idle" | "scanning" | "ready">("idle");
  scanTarget = $state<string>("");
  progress = $state<Progress | null>(null);
  summary = $state<ScanSummary | null>(null);
  error = $state<string | null>(null);
  places = $state<Place[]>([]);
  home = $state<string>("");
  fullDiskAccess = $state<boolean>(true);

  view = $state<View>("explorer");
  /** Root of the treemap and kinds breakdown. */
  focus = $state<NodeInfo | null>(null);
  /** Selected row / treemap block. */
  selected = $state<NodeInfo | null>(null);
  hovered = $state<{ node: NodeInfo | null; path: string } | null>(null);
  highlight = $state<Highlight>({ kind: null, ext: null });
  insights = $state<Insight[]>([]);
  insightKey = $state<string | null>(null);
  menu = $state<{ x: number; y: number; node: NodeInfo } | null>(null);
  /** Bumped whenever the tree changes (rescan, trash), to refetch views. */
  version = $state(0);
  /** Request the tree view to reveal and select this node. */
  revealRequest = $state<{ id: number; seq: number } | null>(null);
  toast = $state<{ text: string; tone: "info" | "error" } | null>(null);
}

export const app = new AppState();

let seq = 0;
export function revealInTree(id: number) {
  app.view = "explorer";
  app.revealRequest = { id, seq: ++seq };
}

let toastTimer: ReturnType<typeof setTimeout> | undefined;
export function showToast(text: string, tone: "info" | "error" = "info") {
  app.toast = { text, tone };
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => (app.toast = null), 4200);
}
