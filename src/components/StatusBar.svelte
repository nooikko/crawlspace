<script lang="ts">
  import { app } from "../lib/state.svelte";
  import { api, type Reclaim } from "../lib/api";
  import { openFullDiskAccess, reclaimable } from "../lib/actions";
  import { bytes, duration, freed, plural, shortPath, truncMiddle } from "../lib/format";

  let selPath = $state("");
  $effect(() => {
    const s = app.selected;
    if (!s) return;
    let stale = false;
    api.nodePath(s.id).then(
      (p) => {
        if (!stale) selPath = p;
      },
      () => {},
    );
    return () => (stale = true);
  });

  let space = $state<Reclaim | null>(null);
  $effect(() => {
    const id = app.selected?.id;
    void app.version;
    space = null;
    if (!id) return;
    let stale = false;
    // Not for every row passed on the way with the arrow keys.
    const timer = setTimeout(async () => {
      const r = await reclaimable(id);
      if (!stale) space = r;
    }, 250);
    return () => {
      stale = true;
      clearTimeout(timer);
    };
  });
  const frees = $derived(space && !app.hovered && freed(space) !== bytes(app.selected?.size ?? 0) ? freed(space) : null);
  const s = $derived(app.summary);
  const left = $derived(app.hovered ? `${shortPath(app.hovered.path, app.home)}` : shortPath(selPath, app.home));
  const leftSize = $derived(app.hovered?.size ?? app.selected?.size ?? 0);
</script>

<footer class="status">
  <span class="path" title={left}>{truncMiddle(left, 120)}</span>
  <span class="ssize num">{bytes(leftSize)}</span>
  {#if frees}
    <span title="This differs from the size because copies and hard links share space">
      Deleting frees {frees}
    </span>
  {/if}
  <span class="gap"></span>
  {#if s}
    {#if s.denied > 0}
      <button class="warn" onclick={openFullDiskAccess} title={s.deniedPaths.slice(0, 12).join("\n")}>
        {plural(s.denied, "folder")} couldn't be read
      </button>
    {/if}
    <span>{plural(s.files, "file")}</span>
    <span>{plural(s.dirs, "folder")}</span>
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
