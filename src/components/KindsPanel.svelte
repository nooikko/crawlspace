<script lang="ts">
  import { app, attempt } from "../lib/state.svelte";
  import { api, type Breakdown } from "../lib/api";
  import { bytes, count, percent, plural } from "../lib/format";
  import { KINDS } from "../lib/kinds";
  import LoadState from "./LoadState.svelte";

  let data = $state<Breakdown | null>(null);
  let failed = $state(false);
  let tries = $state(0);
  let showAll = $state(false);

  $effect(() => {
    const id = app.focus?.id;
    app.version;
    tries;
    if (id === undefined) return;
    let stale = false;
    failed = false;
    attempt(() => api.breakdown(id)).then((b) => {
      if (stale) return;
      if (b) data = b;
      else failed = true;
    });
    return () => (stale = true);
  });

  function toggleKind(k: number) {
    app.highlight = app.highlight.kind === k && app.highlight.ext === null ? { kind: null, ext: null } : { kind: k, ext: null };
  }
  function toggleExt(e: string) {
    app.highlight = app.highlight.ext === e ? { kind: null, ext: null } : { kind: null, ext: e };
  }
  const exts = $derived(data ? (showAll ? data.exts : data.exts.slice(0, 40)) : []);
</script>

<aside class="kinds">
  {#if failed || !data}
    <LoadState {failed} retry={() => tries++} />
  {:else}
    <div class="buried">
      <div class="bhead">
        <span>Hidden from Finder</span>
        <span class="num">{percent(data.hiddenBytes, data.totalBytes)}</span>
      </div>
      <div class="bsize">{bytes(data.hiddenBytes)}</div>
      <div class="strata" aria-hidden="true">
        <span class="hatch" style:width="{(data.hiddenBytes / Math.max(1, data.totalBytes)) * 100}%"></span>
      </div>
      <button class="link" onclick={() => (app.view = "hidden")}>See hidden items</button>
    </div>

    {#if data.exts.length}
      <div class="sec">
        <h3>By kind</h3>
        {#each data.kinds as k}
          <button
            class="krow"
            class:on={app.highlight.kind === k.kind && app.highlight.ext === null}
            onclick={() => toggleKind(k.kind)}
            aria-pressed={app.highlight.kind === k.kind && app.highlight.ext === null}
          >
            <span class="sw" style:background={KINDS[k.kind].color}></span>
            <span class="kname">{k.name}</span>
            <span class="num">{bytes(k.bytes)}</span>
            <span class="num dim">{percent(k.bytes, data.totalBytes)}</span>
          </button>
        {/each}
      </div>

      <div class="sec">
        <h3>By extension</h3>
        {#each exts as e}
          <button
            class="krow"
            class:on={app.highlight.ext === e.ext}
            onclick={() => toggleExt(e.ext)}
            aria-pressed={app.highlight.ext === e.ext}
            title={plural(e.count, "file")}
          >
            <span class="sw" style:background={KINDS[e.kind].color}></span>
            <span class="kname">{e.ext ? `.${e.ext}` : "No extension"}</span>
            <span class="num">{bytes(e.bytes)}</span>
            <span class="num dim">{count(e.count)}</span>
          </button>
        {/each}
        {#if data.exts.length > 40}
          <button class="link more" onclick={() => (showAll = !showAll)}>
            {showAll ? "Show fewer" : `Show all ${data.exts.length}`}
          </button>
        {/if}
      </div>
    {/if}
  {/if}
</aside>

<style>
  .kinds {
    border-left: 1px solid var(--rule);
    background: var(--panel);
    overflow-y: auto;
    padding: 14px 10px 20px;
    min-height: 0;
  }
  .buried {
    padding: 4px 8px 14px;
    border-bottom: 1px solid var(--rule-soft);
    margin-bottom: 12px;
  }
  .bhead {
    display: flex;
    justify-content: space-between;
    font-size: var(--t-sm);
    color: var(--text-2);
  }
  .bsize {
    font-size: var(--t-xl);
    font-weight: 700;
    letter-spacing: -0.02em;
    line-height: 1.15;
    margin: 2px 0 10px;
  }
  .strata {
    height: 12px;
    border-radius: 3px;
    background: var(--sunk);
    overflow: hidden;
    margin-bottom: 8px;
  }
  .strata span {
    display: block;
    height: 100%;
    background-color: var(--text-3);
    --hatch: var(--panel);
  }
  .link {
    font-size: var(--t-sm);
    color: var(--citrine-text);
    font-weight: 500;
  }
  .link:hover {
    text-decoration: underline;
  }
  .sec + .sec {
    margin-top: 16px;
  }
  h3 {
    font-size: var(--t-xs);
    font-weight: 600;
    color: var(--text-3);
    margin: 0 8px 4px;
  }
  .krow {
    width: 100%;
    display: grid;
    grid-template-columns: 11px 1fr auto 44px;
    gap: 8px;
    align-items: center;
    padding: 4px 8px;
    border-radius: 6px;
    font-size: var(--t-sm);
    text-align: left;
  }
  .krow:hover {
    background: var(--raised);
  }
  .krow.on {
    background: var(--select);
    box-shadow: inset 0 0 0 1px var(--select-line);
  }
  .sw {
    width: 11px;
    height: 11px;
    border-radius: 3px;
  }
  .kname {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .dim {
    color: var(--text-3);
    font-size: var(--t-xs);
  }
  .more {
    margin: 6px 8px 0;
  }
</style>
