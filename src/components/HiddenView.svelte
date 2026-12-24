<script lang="ts">
  import { app, attempt } from "../lib/state.svelte";
  import { api, type HiddenReport } from "../lib/api";
  import { bytes, count, percent, shortPath } from "../lib/format";
  import ItemList from "./ItemList.svelte";
  import ViewHeader from "./ViewHeader.svelte";

  let report = $state<HiddenReport | null>(null);
  const root = $derived(app.focus ?? null);

  $effect(() => {
    const id = root?.id;
    app.version;
    if (id === undefined) return;
    let stale = false;
    attempt(() => api.hiddenItems(id, 300)).then((r) => {
      if (!stale && r) report = r;
    });
    return () => (stale = true);
  });
</script>

<div class="view">
  <ViewHeader title="Hidden from Finder" figure={report ? bytes(report.total) : ""}>
    {#if report && root}
      {count(report.count)} hidden items in {shortPath(root.name, app.home)} take up {percent(report.total, root.size)} of
      it. Dotfiles, the Library folder and anything flagged invisible all count. Items inside a hidden folder are
      counted with the folder.
      {#if report.count > report.items.length}Showing the {report.items.length} largest.{/if}
    {/if}
  </ViewHeader>
  <div class="scroll">
    {#if report}
      <ItemList items={report.items} empty="Nothing in this folder is hidden from Finder." />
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
  .scroll {
    overflow-y: auto;
    flex: 1;
  }
</style>
