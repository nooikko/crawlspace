<script lang="ts">
  import { app, attempt } from "../lib/state.svelte";
  import { api, type NodeInfo } from "../lib/api";
  import { bytes, count } from "../lib/format";
  import ItemList from "./ItemList.svelte";
  import ViewHeader from "./ViewHeader.svelte";

  const insight = $derived(app.insights.find((i) => i.key === app.insightKey));
  let items = $state<NodeInfo[] | null>(null);

  $effect(() => {
    const ids = insight?.nodes ?? [];
    let stale = false;
    attempt(() => Promise.all(ids.map((id) => api.nodeInfo(id)))).then((r) => {
      if (!stale && r) items = r;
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
      {#if items}<ItemList {items} empty="Nothing left here." />{/if}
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
