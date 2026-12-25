<script lang="ts">
  import { app, attempt } from "../lib/state.svelte";
  import { api, type NodeInfo } from "../lib/api";
  import { bytes, shortPath } from "../lib/format";
  import { KINDS } from "../lib/kinds";
  import ItemList from "./ItemList.svelte";
  import LoadState from "./LoadState.svelte";
  import ViewHeader from "./ViewHeader.svelte";

  let items = $state<NodeInfo[] | null>(null);
  let failed = $state(false);
  let tries = $state(0);
  const root = $derived(app.focus);

  $effect(() => {
    const id = root?.id;
    const { ext, kind } = app.highlight;
    app.version;
    tries;
    if (id === undefined) return;
    let stale = false;
    failed = false;
    attempt(() => api.largestFiles(id, 300, ext, kind)).then((r) => {
      if (stale) return;
      if (r) items = r;
      else failed = true;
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
  <ViewHeader title="Largest files" figure={items && !failed ? bytes(sum) : ""}>
    {#if items?.length && !failed}
      The {items.length === 1 ? "biggest file" : `${items.length} biggest files`} in {shortPath(root?.name ?? "", app.home)}{only
        ? `, ${only}`
        : ""}.
      {#if items.length > 1}Together they use {bytes(sum)}.{/if}
    {/if}
    {#if only}
      <button class="link" onclick={() => (app.highlight = { kind: null, ext: null })}>Show all files</button>
    {/if}
  </ViewHeader>
  <div class="scroll">
    {#if failed || !items}
      <LoadState {failed} retry={() => tries++} />
    {:else}
      <ItemList {items} empty={only ? "No matching files in this folder." : "There are no files in this folder."} />
    {/if}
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
