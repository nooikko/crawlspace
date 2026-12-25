<script lang="ts">
  import { app, attempt, revealInTree } from "../lib/state.svelte";
  import { api, type NodeInfo } from "../lib/api";
  import { bytes, age, shortPath, truncMiddle } from "../lib/format";
  import { kindColor } from "../lib/kinds";
  import { reveal, trashNode } from "../lib/actions";

  let { items, empty }: { items: NodeInfo[]; empty: string } = $props();
  const scale = $derived(Math.max(1, items[0]?.size ?? 1));
  /** By id, so a new list never borrows the old one's paths while its own load. */
  let paths = $state<Record<number, string>>({});

  $effect(() => {
    const ids = items.map((i) => i.id);
    let stale = false;
    attempt(() => api.paths(ids)).then((p) => {
      if (!stale && p) paths = Object.fromEntries(p.map((path, i) => [ids[i], path]));
    });
    return () => (stale = true);
  });

  function parentOf(p: string | undefined) {
    if (!p) return "";
    const i = p.lastIndexOf("/");
    return shortPath(i > 0 ? p.slice(0, i) : "/", app.home);
  }

  function menu(e: MouseEvent, n: NodeInfo) {
    e.preventDefault();
    app.selected = n;
    app.menu = { x: e.clientX, y: e.clientY, node: n };
  }
</script>

<div class="list" role="list">
  {#each items as n (n.id)}
    <div class="item" role="listitem" oncontextmenu={(e) => menu(e, n)}>
      <span
        class="sw"
        class:dir={n.isDir && !n.package}
        class:hatch={n.inHidden}
        style:background-color={kindColor(n.kind, n.isDir && !n.package)}
      ></span>
      <div class="main">
        <div class="name">{n.name}</div>
        <div class="where" title={paths[n.id]}>{truncMiddle(parentOf(paths[n.id]), 90)}</div>
      </div>
      <div class="meter" aria-hidden="true">
        <span class:hatch={n.inHidden} style:width="{Math.max(0.5, (n.size / scale) * 100)}%"></span>
      </div>
      <div class="size num">{bytes(n.size)}</div>
      <div class="when num">{age(n.mtime)}</div>
      <div class="acts">
        <button class="btn" onclick={() => revealInTree(n.id)}>Show in tree</button>
        <button class="btn" onclick={() => reveal(n.id)}>Reveal in Finder</button>
        <button class="btn danger" onclick={() => trashNode(n)} aria-label="Move {n.name} to the Trash">Trash</button>
      </div>
    </div>
  {/each}
</div>
{#if !items.length}<p class="empty">{empty}</p>{/if}

<style>
  .list {
    display: flex;
    flex-direction: column;
  }
  .empty {
    margin: 0;
    padding: 28px 20px;
    color: var(--text-2);
  }
  .item {
    display: grid;
    grid-template-columns: 12px minmax(0, 1fr) 140px 84px 92px auto;
    align-items: center;
    gap: 14px;
    padding: 8px 20px;
    border-bottom: 1px solid var(--rule-soft);
    font-size: var(--t-sm);
  }
  .item:hover {
    background: var(--panel);
  }
  .sw {
    width: 12px;
    height: 12px;
    border-radius: 3px;
  }
  .sw.dir {
    border-radius: 2px 5px 2px 2px;
    opacity: 0.85;
  }
  .sw.hatch {
    --hatch: rgba(10, 13, 20, 0.7);
  }
  .main {
    min-width: 0;
  }
  .name {
    font-weight: 600;
    font-size: var(--t-md);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .where {
    color: var(--text-3);
    font-size: var(--t-xs);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .meter {
    height: 6px;
    border-radius: 2px;
    background: var(--rule-soft);
    overflow: hidden;
  }
  .meter span {
    display: block;
    height: 100%;
    background-color: var(--text-2);
    --hatch: var(--ground);
  }
  .size {
    font-weight: 600;
  }
  .when {
    color: var(--text-3);
  }
  .acts {
    display: flex;
    gap: 6px;
    opacity: 0;
  }
  .item:hover .acts,
  .item:focus-within .acts {
    opacity: 1;
  }
  .acts .btn {
    height: 24px;
    padding: 0 8px;
    font-size: var(--t-xs);
  }
</style>
