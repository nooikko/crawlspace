<script lang="ts">
  import { app, attempt } from "../lib/state.svelte";
  import { api, type NodeInfo } from "../lib/api";
  import { bytes, shortPath } from "../lib/format";
  import { KINDS } from "../lib/kinds";
  import ItemList from "./ItemList.svelte";
  import ViewHeader from "./ViewHeader.svelte";

  let items = $state<NodeInfo[] | null>(null);
  const root = $derived(app.focus);

  $effect(() => {
    const id = root?.id;
    const { ext, kind } = app.highlight;
    app.version;
    if (id === undefined) return;
    let stale = false;
    attempt(() => api.largestFiles(id, 300, ext, kind)).then((r) => {
      if (!stale && r) items = r;
    });
    return () => (stale = true);
  });
  const sum = $derived((items ?? []).reduce((a, b) => a + b.size, 0));
  const only = $derived.by(() => {
    const { ext, kind } = app.highlight;
    if (ext !== null) return ext ? `only .${ext}` : "only files without an extension";
    return kind !== null ? `only ${KINDS[kind].name.toLowerCase()}` : "";
  });
</script>

<div class="view">
  <ViewHeader title="Largest files" figure={items ? bytes(sum) : ""}>
    {#if items}
      The {items.length} biggest files in {shortPath(root?.name ?? "", app.home)}{only ? `, ${only}` : ""}. Together they
      use {bytes(sum)}.
      {#if only}
        <button class="link" onclick={() => (app.highlight = { kind: null, ext: null })}>Show all files</button>
      {/if}
    {/if}
  </ViewHeader>
  <div class="scroll">
    {#if items}<ItemList {items} empty="No matching files in this folder." />{/if}
  </div>
</div>

<style>
  .view {
    display: flex;
    flex-direction: column;
    min-height: 0;
    flex: 1;
  }
  .link {
    color: var(--citrine-text);
  }
  .link:hover {
    text-decoration: underline;
  }
  .scroll {
    overflow-y: auto;
    flex: 1;
  }
</style>
