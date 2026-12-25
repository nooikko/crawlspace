<script lang="ts">
  import { SvelteMap, SvelteSet } from "svelte/reactivity";
  import { onMount, tick, untrack } from "svelte";
  import { app, attempt } from "../lib/state.svelte";
  import { api, type NodeInfo } from "../lib/api";
  import { bytes, count, percent, plural, age, shortPath } from "../lib/format";
  import { kindColor } from "../lib/kinds";
  import { trashNode, focusNode, reveal } from "../lib/actions";
  import LoadState from "./LoadState.svelte";

  type Row =
    | { type: "node"; node: NodeInfo; depth: number; parentSize: number; open: boolean }
    | { type: "more"; parentId: number; depth: number; count: number; bytes: number };

  const ROW = 26;
  /** Children fetched at a time; "Show more" asks for another page. */
  const PAGE = 3000;
  const cache = new SvelteMap<number, { items: NodeInfo[]; total: number }>();
  const expanded = new SvelteSet<number>([0]);
  let root = $state<NodeInfo | null>(null);
  let scroller: HTMLDivElement;
  let scrollTop = $state(0);
  let viewH = $state(400);

  let loading: Promise<unknown> = Promise.resolve();
  let reloads = 0;
  let failed = $state(false);

  $effect(() => {
    app.version;
    untrack(load);
  });

  function load() {
    failed = false;
    loading = attempt(async () => {
      try {
        await reload();
      } catch (e) {
        failed = true;
        throw e;
      }
    });
  }

  // Fetch everything that's open first, then swap, so the table never blanks
  // or jumps.
  async function reload() {
    const my = ++reloads;
    const [top, ...pages] = await Promise.all([
      api.nodeInfo(0),
      ...[...expanded].map(async (id) => [id, await fetchPage(id, cache.get(id)?.items.length)] as const),
    ]);
    if (my !== reloads) return;
    root = top;
    const fresh = new Map(pages);
    // A folder opened while this ran keeps the page it just loaded.
    for (const id of [...cache.keys()]) if (!fresh.has(id) && !expanded.has(id)) cache.delete(id);
    for (const [id, page] of fresh) cache.set(id, page);
  }

  async function fetchPage(id: number, limit = 0, include?: number) {
    const [items, total] = await api.children(id, Math.max(PAGE, limit), include);
    return { items, total };
  }

  async function toggle(n: NodeInfo) {
    if (!n.hasChildren) return;
    if (expanded.has(n.id)) collapse(n);
    else {
      await attempt(async () => {
        if (!cache.has(n.id)) cache.set(n.id, await fetchPage(n.id));
        expanded.add(n.id);
      });
    }
  }

  /** A selection inside moves up to the folder, so the arrow keys carry on from there. */
  function collapse(n: NodeInfo) {
    expanded.delete(n.id);
    if (app.selected && app.selected.id > n.id && app.selected.id < n.end) select(n);
  }

  async function showMore(id: number) {
    await attempt(async () => cache.set(id, await fetchPage(id, (cache.get(id)?.items.length ?? 0) + PAGE)));
    scroller?.focus({ preventScroll: true });
  }

  const rows = $derived.by(() => {
    const out: Row[] = [];
    if (!root) return out;
    const walk = (n: NodeInfo, depth: number, parentSize: number) => {
      const open = expanded.has(n.id) && cache.has(n.id);
      out.push({ type: "node", node: n, depth, parentSize, open });
      if (!open) return;
      const c = cache.get(n.id);
      if (!c) return;
      for (const ch of c.items) walk(ch, depth + 1, n.size);
      if (c.total > c.items.length) {
        const shown = c.items.reduce((a, b) => a + b.size, 0);
        out.push({ type: "more", parentId: n.id, depth: depth + 1, count: c.total - c.items.length, bytes: n.size - shown });
      }
    };
    walk(root, 0, root.size);
    return out;
  });

  const first = $derived(Math.max(0, Math.floor(scrollTop / ROW) - 8));
  const last = $derived(Math.min(rows.length, Math.ceil((scrollTop + viewH) / ROW) + 8));
  const selIndex = $derived(rows.findIndex((r) => r.type === "node" && r.node.id === app.selected?.id));

  function select(n: NodeInfo) {
    app.selected = n;
  }

  function scrollToIndex(i: number) {
    if (i < 0 || !scroller) return;
    const top = i * ROW;
    const headerH = ROW;
    if (top < scroller.scrollTop) scroller.scrollTop = top;
    else if (top + ROW > scroller.scrollTop + scroller.clientHeight - headerH)
      scroller.scrollTop = top + ROW * 2 - scroller.clientHeight + headerH;
  }

  // Reveal requests from the treemap, insights, and other views.
  $effect(() => {
    const req = app.revealRequest;
    if (!req) return;
    app.revealRequest = null;
    untrack(() => attempt(() => showNode(req.id)));
  });

  // Opening this view starts with a fresh tree, so go back to the selection.
  onMount(() => {
    if (app.selected?.id) app.revealRequest ??= { id: app.selected.id };
  });

  let shows = 0;
  async function showNode(id: number) {
    const my = ++shows;
    await loading;
    const chain = await api.ancestors(id);
    for (const [i, a] of chain.slice(0, -1).entries()) {
      const c = cache.get(a);
      const next = chain[i + 1];
      if (!c?.items.some((n) => n.id === next)) cache.set(a, await fetchPage(a, c?.items.length, next));
      expanded.add(a);
    }
    const node = await api.nodeInfo(id);
    if (my !== shows) return;
    app.selected = node;
    await tick();
    const i = rows.findIndex((r) => r.type === "node" && r.node.id === id);
    if (i >= 0 && scroller) scroller.scrollTop = Math.max(0, i * ROW - scroller.clientHeight / 3);
  }

  // Rows come and go while scrolling, and one that had the focus would take it
  // along. So the table keeps it.
  function onFocus(e: FocusEvent) {
    if (!(e.target as Element).closest(".link")) scroller.focus({ preventScroll: true });
  }

  async function onKey(e: KeyboardEvent) {
    if (e.target !== scroller) return;
    const i = selIndex;
    const row = rows[i];
    const node = row?.type === "node" ? row.node : null;
    // Rows that stand for "more items" can't be selected, so step over them.
    const pick = (j: number, step = 1) => {
      while (rows[j]?.type === "more") j += step;
      const r = rows[j];
      if (r?.type === "node") {
        select(r.node);
        scrollToIndex(j);
      }
    };
    switch (e.key) {
      case "ArrowDown":
        e.preventDefault();
        pick(Math.min(rows.length - 1, i + 1));
        break;
      case "ArrowUp":
        e.preventDefault();
        pick(Math.max(0, i - 1), -1);
        break;
      case "ArrowRight":
        e.preventDefault();
        if (node?.hasChildren && !(row.type === "node" && row.open)) await toggle(node);
        else if (node?.hasChildren) pick(i + 1);
        break;
      case "ArrowLeft":
        e.preventDefault();
        if (node && row.type === "node" && row.open) collapse(node);
        else if (node && node.parent !== 0xffffffff) {
          const j = rows.findIndex((r) => r.type === "node" && r.node.id === node.parent);
          pick(j);
        }
        break;
      case "Enter":
        if (node) await focusNode(node.id);
        break;
      case "Backspace":
      case "Delete":
        if (node && e.metaKey) await trashNode(node);
        break;
    }
  }

  function menu(e: MouseEvent, n: NodeInfo) {
    e.preventDefault();
    select(n);
    app.menu = { x: e.clientX, y: e.clientY, node: n };
  }
</script>

<div class="table">
  <div
    class="scroll"
    bind:this={scroller}
    bind:clientHeight={viewH}
    onscroll={(e) => (scrollTop = e.currentTarget.scrollTop)}
    tabindex="0"
    role="treegrid"
    aria-label="Folder tree"
    aria-activedescendant={selIndex >= first && selIndex < last ? `row-${app.selected?.id}` : undefined}
    onfocusin={onFocus}
    onkeydown={onKey}
  >
    <div class="head row" role="row">
      <span role="columnheader">Name</span>
      <span role="columnheader">Share of folder</span>
      <span role="columnheader" class="num">Size</span>
      <span role="columnheader" class="num">Files</span>
      <span role="columnheader" class="num">Modified</span>
    </div>
    <div class="spacer" style:height="{rows.length * ROW}px">
      {#if !root}<LoadState {failed} retry={load} />{/if}
      {#each rows.slice(first, last) as r, k (r.type === "node" ? r.node.id : `more-${r.parentId}`)}
        {@const top = (first + k) * ROW}
        {#if r.type === "node"}
          {@const n = r.node}
          <!-- svelte-ignore a11y_click_events_have_key_events -->
          <div
            class="row"
            class:sel={app.selected?.id === n.id}
            class:hidden={n.inHidden}
            style:transform="translateY({top}px)"
            id="row-{n.id}"
            role="row"
            aria-level={r.depth + 1}
            tabindex="-1"
            aria-selected={app.selected?.id === n.id}
            aria-expanded={n.hasChildren ? r.open : undefined}
            onclick={() => select(n)}
            ondblclick={() => (n.isDir ? toggle(n) : reveal(n.id))}
            oncontextmenu={(e) => menu(e, n)}
          >
            <span class="name" role="gridcell" style:padding-left="{8 + r.depth * 16}px">
              <button
                class="chev"
                class:open={r.open}
                class:none={!n.hasChildren}
                tabindex="-1"
                aria-label={r.open ? "Collapse" : "Expand"}
                onclick={(e) => {
                  e.stopPropagation();
                  toggle(n);
                }}
                ondblclick={(e) => e.stopPropagation()}
              ></button>
              <span
                class="sw"
                class:dir={n.isDir && !n.package}
                class:hatch={n.hidden}
                style:background-color={kindColor(n.kind, n.isDir && !n.package)}
              ></span>
              <span class="label">{r.depth === 0 ? shortPath(n.name, app.home) : n.name}</span>
              {#if n.denied}<span class="tag">No access</span>{/if}
              {#if n.skipped}<span class="tag">Other volume</span>{/if}
              {#if n.cloud}<span class="tag">iCloud</span>{/if}
              {#if n.hardlink}<span class="tag">Hard link</span>{/if}
            </span>
            <span class="share" role="gridcell">
              <span class="bar"><span class:hatch={n.inHidden} style:width={percent(n.size, r.parentSize).replace("<", "")}></span></span>
              <span class="pct num">{percent(n.size, r.parentSize)}</span>
            </span>
            <span class="num" role="gridcell">{bytes(n.size)}</span>
            <span class="num dim" role="gridcell">{n.isDir ? count(n.files) : ""}</span>
            <span class="num dim" role="gridcell">{age(n.mtime)}</span>
          </div>
        {:else}
          <div class="row more" style:transform="translateY({top}px)" role="row">
            <span class="name" style:padding-left="{8 + r.depth * 16 + 34}px">
              <span class="note">{plural(r.count, "smaller item")}, {bytes(r.bytes)}{r.count === 1 ? "" : " together"}</span>
              <button class="link" onclick={() => showMore(r.parentId)}>Show {count(Math.min(r.count, PAGE))} more</button>
            </span>
          </div>
        {/if}
      {/each}
    </div>
  </div>
</div>

<style>
  .table {
    min-width: 0;
    min-height: 0;
    display: flex;
    flex-direction: column;
    background: var(--ground);
  }
  .scroll {
    flex: 1;
    overflow: auto;
    outline: none;
    position: relative;
  }
  .row {
    display: grid;
    grid-template-columns: minmax(220px, 1fr) 150px 82px 64px 104px;
    align-items: center;
    height: var(--row);
    font-size: var(--t-sm);
    padding-right: 12px;
    column-gap: 10px;
  }
  .head {
    position: sticky;
    top: 0;
    z-index: 2;
    background: var(--panel);
    border-bottom: 1px solid var(--rule);
    color: var(--text-3);
    font-size: var(--t-xs);
    font-weight: 600;
  }
  .head span:first-child {
    padding-left: 12px;
  }
  .spacer {
    position: relative;
  }
  .spacer .row {
    position: absolute;
    left: 0;
    right: 0;
    top: 0;
  }
  .spacer .row:hover {
    background: var(--panel);
  }
  .row.sel,
  .row.sel:hover {
    background: var(--select);
    box-shadow: inset 2px 0 0 var(--citrine);
  }
  .scroll:focus-visible .row.sel {
    box-shadow: inset 2px 0 0 var(--citrine), inset 0 0 0 1px var(--select-line);
  }
  .name {
    display: flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
    white-space: nowrap;
  }
  .label {
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .hidden .label {
    color: var(--text-2);
  }
  .chev {
    width: 14px;
    height: 14px;
    flex: none;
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
  .sw {
    width: 11px;
    height: 11px;
    border-radius: 3px;
    flex: none;
  }
  .sw.dir {
    border-radius: 2px 5px 2px 2px;
    opacity: 0.85;
  }
  .sw.hatch {
    --hatch: rgba(10, 13, 20, 0.7);
  }
  .tag {
    font-size: 10.5px;
    color: var(--text-3);
    border: 1px solid var(--rule);
    border-radius: 4px;
    padding: 0 4px;
    line-height: 15px;
  }
  .share {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .bar {
    flex: 1;
    height: 6px;
    border-radius: 2px;
    background: var(--rule-soft);
    overflow: hidden;
  }
  .bar span {
    display: block;
    height: 100%;
    background-color: var(--text-2);
    --hatch: var(--ground);
  }
  .pct {
    width: 40px;
    color: var(--text-2);
    font-size: var(--t-xs);
  }
  .dim {
    color: var(--text-3);
  }
  .more {
    color: var(--text-3);
  }
  .note {
    font-style: italic;
  }
  .link {
    color: var(--citrine-text);
  }
  .link:hover {
    text-decoration: underline;
  }
</style>
