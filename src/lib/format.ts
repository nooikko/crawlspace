const UNITS = ["B", "KB", "MB", "GB", "TB", "PB"];

/** Decimal units, matching Finder. */
export function bytes(n: number, digits = 1): string {
  if (n < 1000) return `${n} B`;
  // Pick the unit by the rounded figure, so 999.95 KB becomes 1.0 MB and not 1000 KB.
  const round = (v: number) => v.toFixed(Number(v.toFixed(digits)) >= 100 ? 0 : digits);
  let i = 1;
  let v = n / 1000;
  while (Number(round(v)) >= 1000 && i < UNITS.length - 1) {
    v /= 1000;
    i++;
  }
  return `${round(v)} ${UNITS[i]}`;
}

/** What deleting something frees: one figure, or a range if it can't be pinned down. */
export function freed({ min, max }: { min: number; max: number }): string {
  if (bytes(min) === bytes(max)) return bytes(max);
  return min ? `${bytes(min)} to ${bytes(max)}` : `up to ${bytes(max)}`;
}

export function count(n: number): string {
  if (n >= 999_500) return `${(n / 1_000_000).toFixed(n >= 9_950_000 ? 0 : 1)}M`;
  if (n >= 10_000) return `${Math.round(n / 1000)}k`;
  return n.toLocaleString("en-US");
}

/** A count with its noun: "1 file", "12k files". */
export function plural(n: number, one: string, many = `${one}s`): string {
  return `${count(n)} ${n === 1 ? one : many}`;
}

export function percent(part: number, whole: number): string {
  if (!whole || !part) return "0%";
  const p = (part / whole) * 100;
  if (p < 0.1) return "<0.1%";
  return `${p >= 9.95 ? p.toFixed(0) : p.toFixed(1)}%`;
}

export function duration(ms: number): string {
  if (ms < 1000) return `${ms} ms`;
  if (ms < 59_950) return `${(ms / 1000).toFixed(1)} s`;
  const s = Math.round(ms / 1000);
  return `${Math.floor(s / 60)} min ${s % 60} s`;
}

const RTF = new Intl.RelativeTimeFormat("en", { numeric: "auto" });
export function age(epochSecs: number): string {
  if (!epochSecs) return "";
  // Calendar days, so that yesterday evening isn't "Today".
  const days = Math.round((new Date().setHours(0, 0, 0, 0) - new Date(epochSecs * 1000).setHours(0, 0, 0, 0)) / 86_400_000);
  if (days < 1) return "Today";
  if (days < 30) return RTF.format(-days, "day");
  if (days < 365) return RTF.format(-Math.round(days / 30), "month");
  return RTF.format(-Math.round(days / 365), "year");
}

export function shortPath(path: string, home: string): string {
  return home && (path === home || path.startsWith(`${home}/`)) ? "~" + path.slice(home.length) : path;
}

/** Keep the start and end of a long path, eliding the middle. */
export function truncMiddle(s: string, max: number): string {
  if (s.length <= max) return s;
  const keep = max - 1;
  const head = Math.ceil(keep * 0.4);
  return s.slice(0, head) + "…" + s.slice(s.length - (keep - head));
}
