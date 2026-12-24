<script lang="ts">
  import { app, revealInTree } from "../lib/state.svelte";
  import { startScan, focusNode } from "../lib/actions";
  import { api, type Insight } from "../lib/api";
  import { bytes, shortPath } from "../lib/format";

  const GROUP_ORDER = ["Developer", "App data", "Caches", "Backups", "System"];

  const groups = $derived.by(() => {
    const m = new Map<string, Insight[]>();
    for (const i of app.insights) {
      if (i.size < 1_000_000) continue;
      if (!m.has(i.group)) m.set(i.group, []);
      m.get(i.group)!.push(i);
    }
    return GROUP_ORDER.filter((g) => m.has(g)).map((g) => ({
      name: g,
      items: m.get(g)!,
      total: m.get(g)!.reduce((a, b) => a + b.size, 0),
    }));
  });
  const max = $derived(Math.max(1, ...app.insights.map((i) => i.size)));

  async function openInsight(i: Insight) {
    if (i.count === 1 && i.nodes.length === 1) {
      await focusNode(i.nodes[0]);
      revealInTree(i.nodes[0]);
      app.selected = await api.nodeInfo(i.nodes[0]);
    } else {
      app.insightKey = i.key;
      app.view = "insight";
    }
  }
</script>

<aside class="side">
  <section>
    <h2>Scan</h2>
    {#each app.places as p}
      <button
        class="loc"
        class:current={app.summary?.root === p.path}
        onclick={() => startScan(p.path)}
        title={p.path}
      >
        <span>{p.label}</span>
        <span class="dim">{p.path === "/" || p.path.startsWith("/Volumes") ? bytes(p.total - p.free) : shortPath(p.path, app.home)}</span>
      </button>
    {/each}
  </section>

  {#if groups.length}
    <section class="found">
      <h2>Found in this scan</h2>
      {#each groups as g}
        <div class="group">
          <div class="ghead">
            <span>{g.name}</span>
            <span class="dim num">{bytes(g.total)}</span>
          </div>
          {#each g.items as i}
            <button
              class="ins"
              class:on={app.view === "insight" && app.insightKey === i.key}
              onclick={() => openInsight(i)}
              title={i.note}
            >
              <span class="ititle">
                {i.title}{#if i.count > 1}{" "}<span class="dim">({i.count})</span>{/if}
              </span>
              <span class="num isize">{bytes(i.size)}</span>
              <span class="ibar" aria-hidden="true"><span style:width="{(i.size / max) * 100}%"></span></span>
            </button>
          {/each}
        </div>
      {/each}
    </section>
  {/if}
</aside>

<style>
  .side {
    border-right: 1px solid var(--rule);
    background: var(--panel);
    overflow-y: auto;
    padding: 14px 10px 24px;
  }
  section + section {
    margin-top: 22px;
  }
  h2 {
    font-size: var(--t-xs);
    font-weight: 600;
    color: var(--text-3);
    margin: 0 8px 6px;
    letter-spacing: 0.01em;
  }
  .loc {
    width: 100%;
    display: flex;
    justify-content: space-between;
    gap: 8px;
    padding: 5px 8px;
    border-radius: 6px;
    font-size: var(--t-sm);
    text-align: left;
  }
  .loc:hover {
    background: var(--raised);
  }
  .loc.current {
    background: var(--select);
  }
  .dim {
    color: var(--text-3);
    font-weight: 400;
  }
  .loc .dim {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .group + .group {
    margin-top: 12px;
  }
  .ghead {
    display: flex;
    justify-content: space-between;
    font-size: var(--t-sm);
    font-weight: 600;
    padding: 4px 8px;
    border-bottom: 1px solid var(--rule-soft);
    margin-bottom: 2px;
  }
  .ins {
    width: 100%;
    display: grid;
    grid-template-columns: 1fr auto;
    column-gap: 8px;
    row-gap: 3px;
    padding: 5px 8px 6px;
    border-radius: 6px;
    font-size: var(--t-sm);
    text-align: left;
  }
  .ins:hover {
    background: var(--raised);
  }
  .ins.on {
    background: var(--select);
  }
  .ititle {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .isize {
    color: var(--text-2);
  }
  .ibar {
    grid-column: 1 / 3;
    height: 3px;
    border-radius: 2px;
    background: var(--rule-soft);
    overflow: hidden;
  }
  .ibar span {
    display: block;
    height: 100%;
    background: var(--text-3);
  }
</style>
