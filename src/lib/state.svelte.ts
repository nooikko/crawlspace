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
  /** The user asked to stop the scan, and it's winding down. */
  stopping = $state(false);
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
  hovered = $state<{ size: number; path: string } | null>(null);
  highlight = $state<Highlight>({ kind: null, ext: null });
  insights = $state<Insight[]>([]);
  insightTotals = $state<Record<string, number>>({});
  insightKey = $state<string | null>(null);
  menu = $state<{ x: number; y: number; node: NodeInfo } | null>(null);
  /** Bumped whenever the tree changes (rescan, trash), to refetch views. */
  version = $state(0);
  /** Request the tree view to reveal and select this node. The tree clears it. */
  revealRequest = $state<{ id: number } | null>(null);
  toast = $state<{ text: string; tone: "info" | "error" } | null>(null);
}

export const app = new AppState();

export function revealInTree(id: number) {
  app.view = "explorer";
  app.revealRequest = { id };
}

let toastTimer: ReturnType<typeof setTimeout> | undefined;
export function showToast(text: string, tone: "info" | "error" = "info") {
  app.toast = { text, tone };
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => (app.toast = null), 4200);
}

/** Run something the user asked for, and tell them if it fails. */
export async function attempt<T>(fn: () => Promise<T>): Promise<T | undefined> {
  try {
    return await fn();
  } catch (e) {
    showToast(String(e), "error");
  }
}
