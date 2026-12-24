<script lang="ts">
  import { app } from "../lib/state.svelte";
  import { api, type NodeInfo } from "../lib/api";
  import { bytes, count } from "../lib/format";
  import ItemList from "./ItemList.svelte";
  import ViewHeader from "./ViewHeader.svelte";

  const insight = $derived(app.insights.find((i) => i.key === app.insightKey));
  let items = $state<NodeInfo[]>([]);

  $effect(() => {
    const ids = insight?.nodes ?? [];
    Promise.all(ids.map((id) => api.nodeInfo(id))).then((r) => (items = r));
  });
</script>

<div class="view">
  {#if insight}
    <ViewHeader title={insight.title} figure={bytes(insight.size)}>
      {insight.note}
      {#if insight.count > items.length}
        Showing the {items.length} largest of {count(insight.count)}.
      {:else if insight.count > 1}
        {count(insight.count)} locations.
      {/if}
    </ViewHeader>
    <div class="scroll">
      <ItemList {items} scale={items[0]?.size ?? 1} />
    </div>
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
