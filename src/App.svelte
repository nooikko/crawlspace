<script lang="ts">
  import { onMount } from "svelte";
  import { app, attempt } from "./lib/state.svelte";
  import { init, chooseFolder, startScan } from "./lib/actions";
  import { shortPath, truncMiddle } from "./lib/format";
  import Welcome from "./components/Welcome.svelte";
  import Scanning from "./components/Scanning.svelte";
  import Sidebar from "./components/Sidebar.svelte";
  import Explorer from "./components/Explorer.svelte";
  import AppsView from "./components/AppsView.svelte";
  import HiddenView from "./components/HiddenView.svelte";
  import LargestView from "./components/LargestView.svelte";
  import InsightView from "./components/InsightView.svelte";
  import StatusBar from "./components/StatusBar.svelte";
  import LoadState from "./components/LoadState.svelte";
  import ContextMenu from "./components/ContextMenu.svelte";

  onMount(() => {
    attempt(init);
  });

  const tabs = [
    { id: "explorer", label: "Explorer" },
    { id: "hidden", label: "Hidden" },
    { id: "apps", label: "Apps" },
    { id: "largest", label: "Largest files" },
  ] as const;
</script>

<div class="shell">
  <header class="bar" data-tauri-drag-region>
    <div class="mark" data-tauri-drag-region>
      <span class="glyph hatch" aria-hidden="true"></span>
      Crawlspace
    </div>
    {#if app.phase === "ready"}
      <nav class="tabs" aria-label="Views">
        {#each tabs as t}
          <button
            class="tab"
            class:on={app.view === t.id}
            aria-current={app.view === t.id ? "page" : undefined}
            onclick={() => (app.view = t.id)}>{t.label}</button
          >
        {/each}
      </nav>
      <div class="spacer" data-tauri-drag-region></div>
      <div class="target" data-tauri-drag-region title={app.summary?.root}>
        {truncMiddle(shortPath(app.summary?.root ?? "", app.home), 48)}
      </div>
      <button class="btn" onclick={() => app.summary && startScan(app.summary.root)}>Rescan</button>
      <button class="btn" onclick={chooseFolder}>Scan folder…</button>
    {:else}
      <div class="spacer" data-tauri-drag-region></div>
    {/if}
  </header>

  {#if app.phase === "idle"}
    <Welcome />
  {:else if app.phase === "scanning"}
    <Scanning />
  {:else}
    <div class="body">
      <Sidebar />
      <main>
        <!-- Keyed, so a view that broke doesn't take the others with it. -->
        {#key app.view}
          <svelte:boundary onerror={(e) => console.error(e)}>
            {#if app.view === "explorer"}
              <Explorer />
            {:else if app.view === "apps"}
              <AppsView />
            {:else if app.view === "hidden"}
              <HiddenView />
            {:else if app.view === "largest"}
              <LargestView />
            {:else if app.view === "insight"}
              <InsightView />
            {/if}
            {#snippet failed(_, reset)}
              <LoadState failed retry={reset} />
            {/snippet}
          </svelte:boundary>
        {/key}
      </main>
    </div>
    <StatusBar />
  {/if}

  <ContextMenu />
  <!-- Always there, since screen readers only announce changes inside a live region. -->
  <div role="status">
    {#if app.toast}
      <div class="toast" class:error={app.toast.tone === "error"}>{app.toast.text}</div>
    {/if}
  </div>
</div>

<style>
  .shell {
    height: 100%;
    display: grid;
    grid-template-rows: 52px 1fr auto;
    /* Not wider than the window, however long the path in the status bar. */
    grid-template-columns: minmax(0, 1fr);
  }
  .bar {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 0 14px 0 92px;
    border-bottom: 1px solid var(--rule);
    background: var(--panel);
  }
  .mark {
    display: flex;
    align-items: center;
    gap: 8px;
    font-weight: 700;
    font-size: 15px;
    letter-spacing: -0.01em;
    margin-right: 18px;
  }
  .glyph {
    width: 14px;
    height: 14px;
    border-radius: 3px;
    background-color: var(--citrine);
    --hatch: rgba(42, 35, 16, 0.55);
  }
  .tabs {
    display: flex;
    gap: 2px;
    background: var(--sunk);
    padding: 3px;
    border-radius: 9px;
  }
  .tab {
    height: 26px;
    padding: 0 12px;
    border-radius: 7px;
    font-size: var(--t-sm);
    font-weight: 500;
    color: var(--text-2);
  }
  .tab:hover {
    color: var(--text);
  }
  .tab.on {
    background: var(--raised);
    color: var(--text);
    box-shadow: 0 0 0 1px var(--rule);
  }
  .spacer {
    flex: 1;
    align-self: stretch;
  }
  .target {
    font-size: var(--t-sm);
    color: var(--text-2);
    max-width: 280px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .body {
    display: grid;
    grid-template-columns: 252px 1fr;
    min-height: 0;
  }
  main {
    min-width: 0;
    min-height: 0;
    display: flex;
    flex-direction: column;
  }
  .toast {
    position: fixed;
    bottom: 44px;
    left: 50%;
    transform: translateX(-50%);
    background: var(--raised);
    border: 1px solid var(--rule);
    padding: 8px 14px;
    border-radius: 8px;
    font-size: var(--t-sm);
    box-shadow: 0 8px 24px rgba(0, 0, 0, 0.3);
    max-width: 70vw;
    z-index: 50;
  }
  .toast.error {
    border-color: var(--danger);
  }
</style>
