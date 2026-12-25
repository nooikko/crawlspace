<script lang="ts">
  import { flip } from "svelte/animate";
  import { SvelteSet } from "svelte/reactivity";
  import { app } from "../lib/state.svelte";
  import { cancelScan } from "../lib/actions";
  import type { LiveItem } from "../lib/api";
  import { bytes, count, duration, shortPath, truncMiddle } from "../lib/format";

  const p = $derived(app.progress);
  const disk = $derived(app.places.find((x) => x.path === "/"));
  // Only a whole-disk scan has a meaningful denominator.
  const expected = $derived(app.scanTarget === "/" && disk ? disk.total - disk.free : 0);
  const frac = $derived(expected && p ? Math.min(p.bytes / expected, 0.99) : 0);

  // Sizes update every tick, but rows only re-rank once a second so the
  // list doesn't churn while totals race each other.
  let ranking = new Map<number, number[]>();
  let rankedAt = 0;
  const kids = $derived.by(() => {
    const m = new Map<number, LiveItem[]>();
    for (const it of p?.live ?? []) {
      if (!m.has(it.parent)) m.set(it.parent, []);
      m.get(it.parent)!.push(it);
    }
    const now = performance.now();
    if (now - rankedAt > 1000) {
      rankedAt = now;
      ranking = new Map([...m].map(([k, v]) => [k, v.map((x) => x.id)]));
      return m;
    }
    for (const [k, v] of m) {
      const prev = ranking.get(k);
      if (!prev) continue;
      const pos = new Map(prev.map((id, i) => [id, i]));
      v.sort((a, b) => (pos.get(a.id) ?? 1e9) - (pos.get(b.id) ?? 1e9));
    }
    return m;
  });
  const root = $derived(p?.live?.[0]);
  const top = $derived(root ? (kids.get(root.id) ?? []) : []);
  const doneCount = $derived(top.filter((t) => t.done).length);

  // Ids are stable for the whole scan, so expansion survives re-ranking.
  const open = new SvelteSet<number>();
  function toggle(id: number) {
    if (open.has(id)) open.delete(id);
    else open.add(id);
  }
  const reduced = matchMedia("(prefers-reduced-motion: reduce)").matches;
</script>

{#snippet rows(items: LiveItem[], parentBytes: number)}
  {#each items as it (it.id)}
    {@const sub = kids.get(it.id) ?? []}
    <div class="live-item" animate:flip={{ duration: reduced ? 0 : 220 }}>
      <button
        class="lrow"
        class:done={it.done}
        style:padding-left="{12 + (it.depth - 1) * 18}px"
        onclick={() => sub.length && toggle(it.id)}
        aria-expanded={sub.length ? open.has(it.id) : undefined}
      >
        <span class="chev" class:open={open.has(it.id)} class:none={!sub.length}></span>
        <span class="lname" class:dot={it.name.startsWith(".")}>{it.name}</span>
        <span class="lbar" aria-hidden="true">
          <span class:hatch={it.name.startsWith(".")} style:width="{parentBytes ? (it.bytes / parentBytes) * 100 : 0}%"></span>
        </span>
        <span class="lsize">{bytes(it.bytes)}</span>
        <span class="lstate">{it.done ? "Done" : "Counting"}</span>
      </button>
      {#if open.has(it.id) && sub.length}
        {@render rows(sub, it.bytes)}
      {/if}
    </div>
  {/each}
{/snippet}

<section class="scan">
  <div class="inner">
    <div class="head">
      <div>
        <div class="target" role="status">Scanning {shortPath(app.scanTarget, app.home)}</div>
        <div class="big">{bytes(p?.bytes ?? 0)}</div>
        <div class="stats">
          <span><b>{count(p?.files ?? 0)}</b> {p?.files === 1 ? "file" : "files"}</span>
          <span><b>{count(p?.dirs ?? 0)}</b> {p?.dirs === 1 ? "folder" : "folders"}</span>
          <span><b>{duration(p?.elapsedMs ?? 0)}</b></span>
          {#if p && p.files > 0 && p.elapsedMs > 0}
            <span><b>{count(Math.round((p.files + p.dirs) / (p.elapsedMs / 1000)))}</b> items per second</span>
          {/if}
        </div>
      </div>
      <button class="btn" disabled={app.stopping} onclick={cancelScan}>{app.stopping ? "Stopping…" : "Stop scan"}</button>
    </div>

    <div class="meter" class:indeterminate={!expected} aria-hidden="true">
      <div class="fill hatch" style:width={expected ? `${frac * 100}%` : "36%"}></div>
    </div>
    <div class="current" title={p?.current}>{p?.current ? truncMiddle(shortPath(p.current, app.home), 110) : "Starting…"}</div>

    {#if top.length}
      <div class="live">
        <div class="lhead">
          <span>Biggest so far</span>
          <span>{doneCount} of {top.length} {top.length === 1 ? "folder" : "folders"} finished</span>
        </div>
        <div class="list">
          {@render rows(top, root?.bytes ?? 0)}
        </div>
      </div>
    {/if}
  </div>
</section>

<style>
  .scan {
    grid-row: 2 / 4;
    display: flex;
    justify-content: center;
    padding: 36px 32px 24px;
    min-height: 0;
  }
  .inner {
    width: min(820px, 100%);
    display: flex;
    flex-direction: column;
    min-height: 0;
  }
  .head {
    display: flex;
    justify-content: space-between;
    align-items: flex-end;
    gap: 24px;
  }
  .target {
    color: var(--text-2);
    margin-bottom: 4px;
  }
  .big {
    font-size: 64px;
    font-weight: 700;
    letter-spacing: -0.035em;
    line-height: 1;
    margin-bottom: 12px;
  }
  .stats {
    display: flex;
    flex-wrap: wrap;
    gap: 6px 22px;
    color: var(--text-2);
    font-size: var(--t-sm);
  }
  .stats b {
    color: var(--text);
    font-weight: 600;
  }
  .meter {
    height: 8px;
    border-radius: 3px;
    background: var(--sunk);
    overflow: hidden;
    margin: 20px 0 8px;
  }
  .fill {
    height: 100%;
    background-color: var(--citrine);
    --hatch: rgba(42, 35, 16, 0.35);
    transition: width 0.25s linear;
  }
  .indeterminate .fill {
    animation: slide 1.6s ease-in-out infinite;
  }
  @keyframes slide {
    from {
      transform: translateX(-100%);
    }
    to {
      transform: translateX(280%);
    }
  }
  .current {
    font-size: var(--t-xs);
    color: var(--text-3);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    height: 16px;
  }
  .live {
    margin-top: 22px;
    border: 1px solid var(--rule);
    border-radius: 12px;
    background: var(--panel);
    display: flex;
    flex-direction: column;
    min-height: 0;
    flex: 1;
  }
  .lhead {
    display: flex;
    justify-content: space-between;
    padding: 10px 14px;
    font-size: var(--t-sm);
    color: var(--text-2);
    border-bottom: 1px solid var(--rule-soft);
  }
  .lhead span:first-child {
    color: var(--text);
    font-weight: 600;
  }
  .list {
    overflow-y: auto;
    padding: 4px 0 8px;
    min-height: 0;
  }
  .lrow {
    width: 100%;
    display: grid;
    grid-template-columns: 14px minmax(0, 1fr) 34% 84px 70px;
    align-items: center;
    gap: 10px;
    height: 30px;
    padding-right: 14px;
    font-size: var(--t-sm);
    text-align: left;
  }
  .lrow:hover {
    background: var(--raised);
  }
  .chev {
    width: 14px;
    height: 14px;
    position: relative;
  }
  .chev::before {
    content: "";
    position: absolute;
    left: 4px;
    top: 3px;
    border-left: 5px solid var(--text-3);
    border-top: 4px solid transparent;
    border-bottom: 4px solid transparent;
    transition: transform 0.12s;
  }
  .chev.open::before {
    transform: rotate(90deg);
  }
  .chev.none::before {
    display: none;
  }
  .lname {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .lname.dot {
    color: var(--text-2);
  }
  .lbar {
    height: 8px;
    border-radius: 2px;
    background: var(--rule-soft);
    overflow: hidden;
  }
  .lbar span {
    display: block;
    height: 100%;
    background-color: var(--text-3);
    --hatch: var(--panel);
    transition: width 0.3s ease-out;
  }
  .done .lbar span {
    background-color: var(--citrine);
    --hatch: rgba(42, 35, 16, 0.45);
  }
  .lsize {
    text-align: right;
    font-weight: 600;
  }
  .lstate {
    font-size: var(--t-xs);
    color: var(--text-3);
    text-align: right;
  }
  .done .lstate {
    color: var(--citrine-text);
  }
</style>
