<script lang="ts">
  import { app, attempt } from "../lib/state.svelte";
  import { api, type NodeInfo } from "../lib/api";
  import { bytes, count } from "../lib/format";
  import ItemList from "./ItemList.svelte";
  import LoadState from "./LoadState.svelte";
  import ViewHeader from "./ViewHeader.svelte";

  const insight = $derived(app.insights.find((i) => i.key === app.insightKey));
  let loaded = $state<{ key: string; items: NodeInfo[] } | null>(null);
  // Not the previous list under this one's title.
  const items = $derived(loaded && loaded.key === insight?.key ? loaded.items : null);
  let failed = $state(false);
  let tries = $state(0);

  $effect(() => {
    if (!insight) return;
    const { key, nodes } = insight;
    tries;
    let stale = false;
    failed = false;
    attempt(() => Promise.all(nodes.map((id) => api.nodeInfo(id)))).then((r) => {
      if (stale) return;
      if (r) loaded = { key, items: r };
      else failed = true;
    });
    return () => (stale = true);
  });
</script>

<div class="view">
  {#if insight}
    <ViewHeader title={insight.title} figure={bytes(insight.size)}>
      {insight.note}
      {#if items && insight.count > items.length}
        Showing the {items.length} largest of {count(insight.count)}.
      {:else if insight.count > 1}
        {count(insight.count)} locations.
      {/if}
    </ViewHeader>
    <div class="scroll">
      {#if failed || !items}
        <LoadState {failed} retry={() => tries++} />
      {:else}
        <ItemList {items} empty="Nothing left here." />
      {/if}
    </div>
  {:else}
    <ViewHeader title="Nothing left here">Everything on this list is gone. Pick something else from the sidebar.</ViewHeader>
  {/if}
</div>

<style>
  .view {
    display: flex;
    flex-direction: column;
    min-height: 0;
    flex: 1;
  }
  .scroll {
    overflow-y: auto;
    flex: 1;
  }
</style>
