<script lang="ts">
  import { onMount } from "svelte";
  import { devicePixelRatio } from "svelte/reactivity/window";
  import { app, attempt, revealInTree } from "../lib/state.svelte";
  import { api, type NodeInfo } from "../lib/api";
  import { bytes, percent, shortPath } from "../lib/format";
  import { focusNode } from "../lib/actions";
  import LoadState from "./LoadState.svelte";

  let host: HTMLDivElement;
  let base: HTMLCanvasElement;
  let overlay: HTMLCanvasElement;
  let cssW = $state(0);
  let cssH = $state(0);
  const forced = () => document.documentElement.dataset.theme;
  const isDark = () => (forced() ? forced() === "dark" : matchMedia("(prefers-color-scheme: dark)").matches);
  let dark = $state(isDark());
  let busy = $state(false);
  let failed = $state(false);
  let drawn = $state(false);
  let tries = $state(0);

  // Leaf table from the last render, in device pixels.
  let geom: Float32Array | null = null;
  let meta: Uint32Array | null = null;
  let leafCount = 0;
  let dpr = 1;
  let token = 0;

  let hoverIdx = -1;
  /** Set in a leaf's meta when it stands for all the items too small to draw. */
  const REST = 1 << 24;
  let tip = $state<{ x: number; y: number; name: string; size: number; hidden: boolean; path: string } | null>(null);
  let crumbs = $state<NodeInfo[]>([]);

  onMount(() => {
    const mq = matchMedia("(prefers-color-scheme: dark)");
    const onTheme = () => (dark = isDark());
    mq.addEventListener("change", onTheme);
    return () => {
      mq.removeEventListener("change", onTheme);
      clearTimeout(timer);
      app.hovered = null;
    };
  });

  // Re-render on any input change; debounced so window resizes stay smooth.
  let timer: ReturnType<typeof setTimeout> | undefined;
  $effect(() => {
    const id = app.focus?.id;
    const hl = app.highlight;
    const w = cssW;
    const h = cssH;
    const d = dark;
    app.version;
    tries;
    devicePixelRatio.current; // changes when the window moves to another display
    if (id === undefined || w < 4 || h < 4) return;
    clearTimeout(timer);
    timer = setTimeout(() => render(id, w, h, d, hl.kind, hl.ext), geom ? 60 : 0);
  });

  async function render(id: number, w: number, h: number, d: boolean, kind: number | null, ext: string | null) {
    const my = ++token;
    const scale = window.devicePixelRatio || 1;
    const W = Math.round(w * scale);
    const H = Math.round(h * scale);
    busy = true;
    const buf = await attempt(() => api.treemap({ id, width: W, height: H, scale, dark: d, kind, ext }));
    if (my !== token) return;
    busy = false;
    failed = !buf;
    if (!buf || !base) return;
    drawn = true;
    dpr = scale;
    const dv = new DataView(buf);
    const bw = dv.getUint32(0, true);
    const bh = dv.getUint32(4, true);
    const n = dv.getUint32(8, true);
    geom = new Float32Array(buf, 16, n * 6);
    meta = new Uint32Array(buf, 16, n * 6);
    leafCount = n;
    const px = new Uint8ClampedArray(buf, 16 + n * 24, bw * bh * 4);
    base.width = bw;
    base.height = bh;
    overlay.width = bw;
    overlay.height = bh;
    base.getContext("2d")!.putImageData(new ImageData(px, bw, bh), 0, 0);
    clearHover();
  }

  function leafAt(e: MouseEvent): number {
    if (!geom) return -1;
    // By the bitmap's own size: during a resize the last one is stretched to fit.
    const r = overlay.getBoundingClientRect();
    const x = ((e.clientX - r.left) * base.width) / r.width;
    const y = ((e.clientY - r.top) * base.height) / r.height;
    for (let i = 0; i < leafCount; i++) {
      const o = i * 6;
      const lx = geom[o], ly = geom[o + 1];
      if (x >= lx && y >= ly && x < lx + geom[o + 2] && y < ly + geom[o + 3]) return i;
    }
    return -1;
  }

  function drawOverlay() {
    if (!overlay) return;
    const ctx = overlay.getContext("2d")!;
    ctx.clearRect(0, 0, overlay.width, overlay.height);
    if (!geom || !meta) return;
    const sel = app.selected;
    if (sel) {
      // Union of every leaf inside the selected subtree (preorder range).
      let x0 = Infinity, y0 = Infinity, x1 = -Infinity, y1 = -Infinity;
      for (let i = 0; i < leafCount; i++) {
        const id = meta[i * 6 + 4];
        if (id >= sel.id && id < sel.end) {
          const o = i * 6;
          x0 = Math.min(x0, geom[o]);
          y0 = Math.min(y0, geom[o + 1]);
          x1 = Math.max(x1, geom[o] + geom[o + 2]);
          y1 = Math.max(y1, geom[o + 1] + geom[o + 3]);
        }
      }
      if (x1 > x0 && !(sel.id === app.focus?.id)) {
        ctx.lineWidth = 2 * dpr;
        ctx.strokeStyle = "rgba(0,0,0,0.55)";
        ctx.strokeRect(x0 + dpr * 2, y0 + dpr * 2, x1 - x0 - dpr * 2, y1 - y0 - dpr * 2);
        ctx.strokeStyle = "#f3e2a6";
        ctx.strokeRect(x0 + dpr, y0 + dpr, x1 - x0 - dpr * 2, y1 - y0 - dpr * 2);
      }
    }
    if (hoverIdx >= 0) {
      const o = hoverIdx * 6;
      ctx.lineWidth = 1 * dpr;
      ctx.strokeStyle = "rgba(255,255,255,0.85)";
      ctx.strokeRect(geom[o] + 0.5 * dpr, geom[o + 1] + 0.5 * dpr, geom[o + 2] - dpr, geom[o + 3] - dpr);
    }
  }

  $effect(() => {
    app.selected;
    drawOverlay();
  });

  $effect(() => {
    const f = app.focus;
    if (!f) return;
    let stale = false;
    attempt(async () => {
      const ids = await api.ancestors(f.id);
      const nodes = await Promise.all(ids.map((i) => api.nodeInfo(i)));
      if (!stale) crumbs = nodes;
    });
    return () => (stale = true);
  });

  let hoverSeq = 0;
  async function onMove(e: MouseEvent) {
    const i = leafAt(e);
    const tx = e.clientX - host.getBoundingClientRect().left;
    const ty = e.clientY - host.getBoundingClientRect().top;
    if (i === hoverIdx) {
      if (tip) tip = { ...tip, x: tx, y: ty };
      return;
    }
    hoverIdx = i;
    drawOverlay();
    if (i < 0 || !meta) {
      tip = null;
      app.hovered = null;
      return;
    }
    const id = meta[i * 6 + 4];
    const rest = (meta[i * 6 + 5] & REST) !== 0;
    // Area is proportional to size, which is all we know about these items.
    const share = (geom![i * 6 + 2] * geom![i * 6 + 3]) / (base.width * base.height);
    const seq = ++hoverSeq;
    let node: NodeInfo, path: string;
    try {
      [node, [path]] = await Promise.all([api.nodeInfo(id), api.paths([id])]);
    } catch {
      return;
    }
    if (seq !== hoverSeq) return;
    const size = rest ? Math.round(share * (app.focus?.size ?? 0)) : node.size;
    tip = { x: tx, y: ty, name: rest ? `Smaller items in ${shortPath(node.name, app.home)}` : node.name, size, hidden: node.inHidden, path };
    app.hovered = { size, path };
  }

  function clearHover() {
    hoverSeq++;
    hoverIdx = -1;
    tip = null;
    app.hovered = null;
    drawOverlay();
  }

  // Not from the hover: after zooming in there is none until the mouse moves.
  function idAt(e: MouseEvent): number | null {
    const i = leafAt(e);
    return i < 0 || !meta ? null : meta[i * 6 + 4];
  }

  function onClick(e: MouseEvent) {
    const id = idAt(e);
    if (id !== null) revealInTree(id);
  }

  async function onDbl(e: MouseEvent) {
    const id = idAt(e);
    if (id !== null) await focusNode(id);
  }

  async function onContext(e: MouseEvent) {
    e.preventDefault();
    const id = idAt(e);
    if (id === null) return;
    const node = await attempt(() => api.nodeInfo(id));
    if (!node) return;
    app.selected = node;
    app.menu = { x: e.clientX, y: e.clientY, node };
  }

  let tipW = $state(0);
  let tipH = $state(0);
  const tipLeft = $derived(tip ? (tip.x + 16 + tipW > cssW ? Math.max(0, tip.x - 10 - tipW) : tip.x + 16) : 0);
  const tipTop = $derived(tip ? (tip.y + 18 + tipH > cssH ? Math.max(0, tip.y - 10 - tipH) : tip.y + 18) : 0);
</script>

<section class="tm">
  <div class="crumbs">
    {#each crumbs as c, i}
      {#if i > 0}<span class="sep">/</span>{/if}
      <button class="crumb" class:last={i === crumbs.length - 1} onclick={() => (app.focus = c)}>
        {i === 0 ? shortPath(c.name, app.home) : c.name}
      </button>
    {/each}
    <span class="cr-size">{app.focus ? bytes(app.focus.size) : ""}</span>
    {#if app.highlight.kind !== null || app.highlight.ext !== null}
      <button class="clear" onclick={() => (app.highlight = { kind: null, ext: null })}>Clear highlight</button>
    {/if}
    <span class="hint">Click to select, double-click to zoom in</span>
  </div>
  <!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
  <div
    class="stage"
    class:busy
    bind:this={host}
    bind:clientWidth={cssW}
    bind:clientHeight={cssH}
    onmousemove={onMove}
    onmouseleave={clearHover}
    onclick={onClick}
    ondblclick={onDbl}
    oncontextmenu={onContext}
  >
    <canvas bind:this={base}></canvas>
    <canvas bind:this={overlay}></canvas>
    {#if failed || !drawn}
      <!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
      <div class="over" onclick={(e) => e.stopPropagation()}><LoadState {failed} retry={() => tries++} /></div>
    {:else if app.focus?.size === 0}<p class="blank">Nothing in this folder takes up space.</p>{/if}
    {#if tip}
      <div class="tip" bind:offsetWidth={tipW} bind:offsetHeight={tipH} style:left="{tipLeft}px" style:top="{tipTop}px">
        <div class="tname">{tip.name}</div>
        <div class="tmeta">
          <b>{bytes(tip.size)}</b>
          {#if app.focus}<span>{percent(tip.size, app.focus.size)} of this view</span>{/if}
          {#if tip.hidden}<span class="hid"><i class="hatch"></i>Hidden</span>{/if}
        </div>
        <div class="tpath">{shortPath(tip.path, app.home)}</div>
      </div>
    {/if}
  </div>
</section>

<style>
  .tm {
    display: grid;
    grid-template-rows: 30px 1fr;
    min-height: 0;
    background: var(--ground);
  }
  .crumbs {
    display: flex;
    align-items: center;
    gap: 2px;
    padding: 0 10px;
    font-size: var(--t-sm);
    overflow: hidden;
    white-space: nowrap;
    border-bottom: 1px solid var(--rule-soft);
  }
  .crumb {
    padding: 2px 5px;
    border-radius: 5px;
    color: var(--text-2);
    max-width: 220px;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .crumb:hover {
    background: var(--raised);
    color: var(--text);
  }
  .crumb.last {
    color: var(--text);
    font-weight: 600;
  }
  .sep {
    color: var(--text-3);
  }
  .cr-size {
    margin-left: 8px;
    color: var(--text-3);
  }
  .clear {
    margin-left: 12px;
    color: var(--citrine-text);
    font-weight: 500;
  }
  .hint {
    margin-left: auto;
    color: var(--text-3);
    font-size: var(--t-xs);
    padding-left: 12px;
  }
  .stage {
    position: relative;
    min-height: 0;
    overflow: hidden;
  }
  .stage canvas {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
  }
  .over {
    position: absolute;
    inset: 0;
    display: grid;
    place-items: center;
    background: var(--ground);
  }
  .blank {
    position: absolute;
    inset: 0;
    display: grid;
    place-items: center;
    margin: 0;
    color: var(--text-2);
  }
  .stage.busy canvas:first-child {
    opacity: 0.92;
  }
  .tip {
    position: absolute;
    z-index: 3;
    pointer-events: none;
    background: var(--panel);
    border: 1px solid var(--rule);
    border-radius: 8px;
    padding: 8px 10px;
    width: max-content;
    max-width: 280px;
    box-shadow: 0 10px 28px rgba(0, 0, 0, 0.35);
    font-size: var(--t-sm);
  }
  .tname {
    font-weight: 600;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .tmeta {
    display: flex;
    gap: 10px;
    color: var(--text-2);
    margin: 2px 0 4px;
    align-items: center;
  }
  .tmeta b {
    color: var(--text);
  }
  .hid {
    display: inline-flex;
    gap: 5px;
    align-items: center;
  }
  .hid i {
    width: 12px;
    height: 10px;
    border-radius: 2px;
    background-color: var(--text-3);
    --hatch: var(--panel);
  }
  .tpath {
    font-size: var(--t-xs);
    color: var(--text-3);
    word-break: break-all;
  }
</style>
