<script lang="ts">
  import { app } from "../lib/state.svelte";
  import { api, type NodeInfo } from "../lib/api";
  import { bytes, shortPath } from "../lib/format";
  import ItemList from "./ItemList.svelte";
  import ViewHeader from "./ViewHeader.svelte";

  let items = $state<NodeInfo[]>([]);
  const root = $derived(app.focus);

  $effect(() => {
    const id = root?.id;
    const ext = app.highlight.ext;
    app.version;
    if (id === undefined) return;
    api.largestFiles(id, 300, ext ?? undefined).then((r) => (items = r));
  });
  const sum = $derived(items.reduce((a, b) => a + b.size, 0));
</script>

<div class="view">
  <ViewHeader title="Largest files" figure={bytes(sum)}>
    The {items.length} biggest files in {shortPath(root?.name ?? "", app.home)}{app.highlight.ext !== null
      ? app.highlight.ext ? `, only .${app.highlight.ext}` : ", only files without an extension"
      : ""}. Together they use {bytes(sum)}.
  </ViewHeader>
  <div class="scroll">
    <ItemList {items} scale={items[0]?.size ?? 1} />
  </div>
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
