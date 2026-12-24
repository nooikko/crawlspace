const UNITS = ["B", "KB", "MB", "GB", "TB", "PB"];

/** Decimal units, matching Finder. */
export function bytes(n: number, digits = 1): string {
  if (n < 1000) return `${n} B`;
  let i = 0;
  let v = n;
  while (v >= 1000 && i < UNITS.length - 1) {
    v /= 1000;
    i++;
  }
  const d = v >= 100 ? 0 : digits;
  return `${v.toFixed(d)} ${UNITS[i]}`;
}

/** What deleting something frees: one figure, or a range if it can't be pinned down. */
export function freed({ min, max }: { min: number; max: number }): string {
  if (bytes(min) === bytes(max)) return bytes(max);
  return min ? `${bytes(min)} to ${bytes(max)}` : `up to ${bytes(max)}`;
}

export function count(n: number): string {
  if (n >= 1_000_000) return `${(n / 1_000_000).toFixed(n >= 10_000_000 ? 0 : 1)}M`;
  if (n >= 10_000) return `${Math.round(n / 1000)}k`;
  return n.toLocaleString("en-US");
}

export function percent(part: number, whole: number): string {
  if (!whole) return "0%";
  const p = (part / whole) * 100;
  if (p > 0 && p < 0.1) return "<0.1%";
  return `${p >= 10 ? p.toFixed(0) : p.toFixed(1)}%`;
}

export function duration(ms: number): string {
  if (ms < 1000) return `${ms} ms`;
  const s = ms / 1000;
  if (s < 60) return `${s.toFixed(1)} s`;
  return `${Math.floor(s / 60)} min ${Math.round(s % 60)} s`;
}

const RTF = new Intl.RelativeTimeFormat("en", { numeric: "auto" });
export function age(epochSecs: number): string {
  if (!epochSecs) return "";
  const days = (Date.now() / 1000 - epochSecs) / 86400;
  if (days < 1) return "Today";
  if (days < 30) return RTF.format(-Math.round(days), "day");
  if (days < 365) return RTF.format(-Math.round(days / 30), "month");
  return RTF.format(-Math.round(days / 365), "year");
}

export function shortPath(path: string, home: string): string {
  return home && path.startsWith(home) ? "~" + path.slice(home.length) : path;
}

/** Keep the start and end of a long path, eliding the middle. */
export function truncMiddle(s: string, max: number): string {
  if (s.length <= max) return s;
  const keep = max - 1;
  const head = Math.ceil(keep * 0.4);
  return s.slice(0, head) + "…" + s.slice(s.length - (keep - head));
}
