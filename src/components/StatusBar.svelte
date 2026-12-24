<script lang="ts">
  import { app } from "../lib/state.svelte";
  import { api } from "../lib/api";
  import { bytes, count, duration, shortPath, truncMiddle } from "../lib/format";

  let selPath = $state("");
  $effect(() => {
    const s = app.selected;
    if (s) api.nodePath(s.id).then((p) => (selPath = p));
  });
  const s = $derived(app.summary);
  const left = $derived(app.hovered ? `${shortPath(app.hovered.path, app.home)}` : shortPath(selPath, app.home));
  const leftSize = $derived(app.hovered?.node ? app.hovered.node.size : app.selected?.size ?? 0);
</script>

<footer class="status">
  <span class="path" title={left}>{truncMiddle(left, 120)}</span>
  <span class="ssize num">{bytes(leftSize)}</span>
  <span class="gap"></span>
  {#if s}
    {#if s.denied > 0}
      <button class="warn" onclick={() => api.openFullDiskAccess()} title={s.deniedPaths.slice(0, 12).join("\n")}>
        {count(s.denied)} folders couldn't be read
      </button>
    {/if}
    <span>{count(s.files)} files</span>
    <span>{count(s.dirs)} folders</span>
    <span>Scanned in {duration(s.scanMs + s.buildMs)}</span>
    {#if s.volumeTotal}<span>{bytes(s.volumeFree)} free on disk</span>{/if}
  {/if}
</footer>

<style>
  .status {
    display: flex;
    align-items: center;
    gap: 16px;
    height: 28px;
    padding: 0 14px;
    border-top: 1px solid var(--rule);
    background: var(--panel);
    font-size: var(--t-xs);
    color: var(--text-3);
    white-space: nowrap;
  }
  .path {
    color: var(--text-2);
    overflow: hidden;
    text-overflow: ellipsis;
    min-width: 0;
  }
  .ssize {
    color: var(--text);
    font-weight: 600;
  }
  .gap {
    flex: 1;
  }
  .warn {
    color: var(--citrine-text);
  }
  .warn:hover {
    text-decoration: underline;
  }
</style>
