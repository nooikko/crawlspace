import { invoke } from "@tauri-apps/api/core";

export interface NodeInfo {
  id: number;
  name: string;
  size: number;
  files: number;
  mtime: number;
  isDir: boolean;
  hidden: boolean;
  inHidden: boolean;
  package: boolean;
  denied: boolean;
  skipped: boolean;
  cloud: boolean;
  hardlink: boolean;
  kind: number;
  ext: string;
  hasChildren: boolean;
  parent: number;
  end: number;
}

export interface LiveItem {
  id: number;
  parent: number;
  name: string;
  depth: number;
  bytes: number;
  files: number;
  done: boolean;
}

export interface Progress {
  files: number;
  dirs: number;
  bytes: number;
  denied: number;
  elapsedMs: number;
  current: string;
  /** Running totals for folders near the scan root, largest first per parent. */
  live: LiveItem[];
}

export interface ScanSummary {
  root: string;
  files: number;
  dirs: number;
  nodes: number;
  bytes: number;
  logical: number;
  denied: number;
  deniedPaths: string[];
  scanMs: number;
  buildMs: number;
  cancelled: boolean;
  volumeTotal: number;
  volumeFree: number;
}

export interface ExtStat { ext: string; kind: number; bytes: number; count: number }
export interface KindStat { kind: number; name: string; bytes: number; count: number }
export interface Breakdown { exts: ExtStat[]; kinds: KindStat[]; hiddenBytes: number; totalBytes: number }

export interface Insight {
  key: string;
  title: string;
  group: string;
  note: string;
  size: number;
  count: number;
  nodes: number[];
  path: string;
}

export interface AppPart { location: string; id: number; size: number }
export interface AppFootprint {
  name: string;
  bundleId: string | null;
  appId: number | null;
  appSize: number;
  dataSize: number;
  total: number;
  parts: AppPart[];
}

export interface Place { label: string; path: string; total: number; free: number }
export interface HiddenReport { items: NodeInfo[]; total: number; count: number }

export const api = {
  startScan: (path: string) => invoke<void>("start_scan", { path }),
  cancelScan: () => invoke<void>("cancel_scan"),
  nodeInfo: (id: number) => invoke<NodeInfo>("node_info", { id }),
  children: (id: number, limit = 3000) => invoke<[NodeInfo[], number]>("children", { id, limit }),
  ancestors: (id: number) => invoke<number[]>("ancestors", { id }),
  nodePath: (id: number) => invoke<string>("node_path", { id }),
  paths: (ids: number[]) => invoke<string[]>("paths", { ids }),
  findPath: (path: string) => invoke<number | null>("find_path", { path }),
  breakdown: (id: number) => invoke<Breakdown>("breakdown", { id }),
  largestFiles: (id: number, limit: number, ext?: string) =>
    invoke<NodeInfo[]>("largest_files", { id, limit, ext: ext ?? null }),
  hiddenItems: (id: number, limit: number) => invoke<HiddenReport>("hidden_items", { id, limit }),
  insights: () => invoke<Insight[]>("get_insights"),
  apps: () => invoke<AppFootprint[] | null>("app_footprints"),
  treemap: (args: { id: number; width: number; height: number; scale: number; dark: boolean; kind: number | null; ext: string | null }) =>
    invoke<ArrayBuffer>("treemap", args),
  reveal: (id: number) => invoke<void>("reveal", { id }),
  trash: (id: number) => invoke<void>("trash_node", { id }),
  openFullDiskAccess: () => invoke<void>("open_full_disk_access"),
  places: () => invoke<Place[]>("places"),
  hasFullDiskAccess: () => invoke<boolean>("has_full_disk_access"),
};
