<script lang="ts">
  import { app, attempt, revealInTree } from "../lib/state.svelte";
  import { api, type AppFootprint } from "../lib/api";
  import { bytes, plural } from "../lib/format";
  import { reveal, trashNode, startScan } from "../lib/actions";
  import LoadState from "./LoadState.svelte";
  import ViewHeader from "./ViewHeader.svelte";

  let apps = $state<AppFootprint[] | null | undefined>(undefined);
  let failed = $state(false);
  let tries = $state(0);
  let open = $state<string | null>(null);
  let query = $state("");

  $effect(() => {
    app.version;
    tries;
    let stale = false;
    failed = false;
    attempt(api.apps).then((a) => {
      if (stale) return;
      if (a !== undefined) apps = a;
      else failed = true;
    });
    return () => (stale = true);
  });

  // Lightness steps for Library locations; the app bundle itself uses the apps hue.
  const LOC_SHADE: Record<string, number> = {
    "Application Support": 0.95,
    Containers: 0.8,
    "Group Containers": 0.68,
    Caches: 0.56,
    Logs: 0.46,
    "Web storage": 0.4,
    WebKit: 0.36,
    "Saved state": 0.32,
    Preferences: 0.3,
    Cookies: 0.28,
    Scripts: 0.26,
  };

  const shown = $derived(
    (apps ?? []).filter(
      (a) => !query || a.name.toLowerCase().includes(query.toLowerCase()) || a.bundleId?.toLowerCase().includes(query.toLowerCase()),
    ),
  );
  const max = $derived(Math.max(1, ...(apps ?? []).map((a) => a.total)));
  const dataTotal = $derived((apps ?? []).reduce((s, a) => s + a.dataSize, 0));

  async function trashPart(id: number) {
    const node = await attempt(() => api.nodeInfo(id));
    if (node) await trashNode(node);
  }
</script>

<div class="view">
  {#if failed}
    <ViewHeader title="App data" />
    <LoadState {failed} retry={() => tries++} />
  {:else if apps === null}
    <ViewHeader title="App data">
      App data lives in your Library folder, which this scan doesn't include.
    </ViewHeader>
    <div class="empty">
      <button class="btn primary" onclick={() => startScan(app.home)}>Scan your home folder</button>
    </div>
  {:else if apps}
    <ViewHeader title="App data" figure={bytes(dataTotal)}>
      What each app keeps in ~/Library: support files, sandbox containers, caches, logs and settings, matched to the
      app that owns them. {plural(apps.length, "app")} found.
    </ViewHeader>
    <div class="tools">
      <input type="search" placeholder="Filter apps" bind:value={query} aria-label="Filter apps" />
      <div class="legend">
        <span><i style:background="var(--app)"></i>App bundle</span>
        <span><i style:opacity="0.95"></i>Application Support</span>
        <span><i style:opacity="0.8"></i>Containers</span>
        <span><i style:opacity="0.56"></i>Caches</span>
        <span><i style:opacity="0.36"></i>Other</span>
      </div>
    </div>
    <div class="scroll">
      {#each shown as a (a.name)}
        <div class="app" class:open={open === a.name}>
          <button class="arow" onclick={() => (open = open === a.name ? null : a.name)} aria-expanded={open === a.name}>
            <div class="aname">
              <span>{a.name}</span>
              {#if a.bundleId && a.bundleId !== a.name}<span class="bid">{a.bundleId}</span>{/if}
            </div>
            <div class="stack" style:width="{(a.total / max) * 100}%" aria-hidden="true">
              {#if a.appSize}<span class="seg app-seg" style:flex-grow={a.appSize}></span>{/if}
              {#each a.parts as p}
                <span class="seg" style:flex-grow={p.size} style:opacity={LOC_SHADE[p.location] ?? 0.3}></span>
              {/each}
            </div>
            <div class="num tot">{bytes(a.total)}</div>
          </button>
          {#if open === a.name}
            <div class="parts">
              {#if a.appId !== null}
                <div class="part">
                  <span>App bundle</span>
                  <span class="num">{bytes(a.appSize)}</span>
                  <span class="acts">
                    <button class="btn" onclick={() => revealInTree(a.appId!)}>Show in tree</button>
                    <button class="btn" onclick={() => reveal(a.appId!)}>Reveal in Finder</button>
                  </span>
                </div>
              {/if}
              {#each a.parts as p}
                <div class="part">
                  <span class="pname">{p.location} <span class="bid">{p.name}</span></span>
                  <span class="num">{bytes(p.size)}</span>
                  <span class="acts">
                    <button class="btn" onclick={() => revealInTree(p.id)}>Show in tree</button>
                    <button class="btn" onclick={() => reveal(p.id)}>Reveal in Finder</button>
                    <button class="btn danger" onclick={() => trashPart(p.id)}>Trash</button>
                  </span>
                </div>
              {/each}
            </div>
          {/if}
        </div>
      {:else}
        <div class="empty">{query ? `No app matches “${query}”.` : "No app data in this scan."}</div>
      {/each}
    </div>
  {:else}
    <ViewHeader title="App data">Matching Library folders to your apps…</ViewHeader>
  {/if}
</div>

<style>
  .view {
    display: flex;
    flex-direction: column;
    min-height: 0;
    flex: 1;
    --app: #a9524a;
    --loc: #8fa6c4;
  }
  .empty {
    padding: 24px 20px;
    color: var(--text-2);
  }
  .tools {
    display: flex;
    align-items: center;
    gap: 20px;
    padding: 10px 20px;
    border-bottom: 1px solid var(--rule-soft);
  }
  input[type="search"] {
    font: inherit;
    font-size: var(--t-sm);
    color: var(--text);
    background: var(--sunk);
    border: 1px solid var(--rule);
    border-radius: 7px;
    height: 28px;
    padding: 0 10px;
    width: 220px;
    outline: none;
  }
  input[type="search"]:focus {
    border-color: var(--select-line);
  }
  .legend {
    display: flex;
    gap: 14px;
    font-size: var(--t-xs);
    color: var(--text-3);
  }
  .legend span {
    display: inline-flex;
    align-items: center;
    gap: 5px;
  }
  .legend i {
    width: 10px;
    height: 10px;
    border-radius: 2px;
    background: var(--loc);
  }
  .scroll {
    overflow-y: auto;
    flex: 1;
  }
  .app {
    border-bottom: 1px solid var(--rule-soft);
  }
  .arow {
    width: 100%;
    display: grid;
    grid-template-columns: minmax(180px, 280px) 1fr 90px;
    gap: 16px;
    align-items: center;
    padding: 9px 20px;
    text-align: left;
  }
  .arow:hover,
  .open .arow {
    background: var(--panel);
  }
  .aname {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }
  .aname span:first-child {
    font-weight: 600;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .bid {
    font-size: var(--t-xs);
    color: var(--text-3);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .pname {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .stack {
    display: flex;
    height: 12px;
    min-width: 3px;
    border-radius: 3px;
    overflow: hidden;
    gap: 1px;
  }
  .seg {
    background: var(--loc);
    min-width: 1px;
  }
  .seg.app-seg {
    background: var(--app);
    opacity: 1;
  }
  .tot {
    font-weight: 600;
  }
  .parts {
    padding: 4px 20px 12px 36px;
    background: var(--panel);
  }
  .part {
    display: grid;
    grid-template-columns: minmax(200px, 420px) 90px 1fr;
    gap: 16px;
    align-items: center;
    padding: 4px 0;
    font-size: var(--t-sm);
  }
  .acts {
    display: flex;
    gap: 6px;
  }
  .acts .btn {
    height: 24px;
    padding: 0 8px;
    font-size: var(--t-xs);
  }
</style>
