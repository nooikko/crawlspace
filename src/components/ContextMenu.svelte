<script lang="ts">
  import { app, revealInTree } from "../lib/state.svelte";
  import type { NodeInfo } from "../lib/api";
  import { copyPath, trashNode, focusNode, reveal } from "../lib/actions";

  let el = $state<HTMLDivElement>();
  const m = $derived(app.menu);

  function close() {
    app.menu = null;
  }
  // Closing clears `m`, so the action gets the node handed to it.
  function run(fn: (node: NodeInfo) => unknown) {
    const node = app.menu?.node;
    close();
    if (node) fn(node);
  }
  $effect(() => {
    if (!m || !el) return;
    const opener = document.activeElement;
    el.querySelector("button")?.focus();
    return () => {
      if (opener instanceof HTMLElement && opener.isConnected) opener.focus({ preventScroll: true });
    };
  });
  function onKey(e: KeyboardEvent) {
    if (e.key === "Escape") {
      e.preventDefault(); // or it also leaves full screen
      close();
    }
    if (e.key === "Tab") e.preventDefault();
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      const items = [...(el?.querySelectorAll<HTMLButtonElement>("button:enabled") ?? [])];
      const i = items.indexOf(document.activeElement as HTMLButtonElement);
      items.at(e.key === "ArrowDown" ? (i + 1) % items.length : Math.max(i, 0) - 1)?.focus();
    }
  }
  let width = $state(0);
  let height = $state(0);
  const left = $derived(m ? Math.min(m.x, window.innerWidth - width - 8) : 0);
  const top = $derived(m ? Math.min(m.y, window.innerHeight - height - 8) : 0);
</script>

<svelte:window onblur={close} onresize={close} />

{#if m}
  <!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
  <div class="scrim" onclick={close} oncontextmenu={(e) => { e.preventDefault(); close(); }}></div>
  <div class="menu" bind:this={el} bind:offsetWidth={width} bind:offsetHeight={height} style:left="{left}px" style:top="{top}px" role="menu" tabindex="-1" onkeydown={onKey}>
    <div class="title">{m.node.name}</div>
    {#if app.view !== "explorer"}
      <button role="menuitem" onclick={() => run((n) => revealInTree(n.id))}>Show in tree</button>
    {/if}
    {#if m.node.isDir}
      <button role="menuitem" onclick={() => run((n) => { app.view = "explorer"; focusNode(n.id); })}>Zoom treemap here</button>
    {/if}
    <button role="menuitem" onclick={() => run((n) => reveal(n.id))}>Reveal in Finder</button>
    <button role="menuitem" onclick={() => run(copyPath)}>Copy path</button>
    <hr />
    <button role="menuitem" class="danger" disabled={m.node.id === 0} onclick={() => run(trashNode)}>Move to Trash…</button>
  </div>
{/if}

<style>
  .scrim {
    position: fixed;
    inset: 0;
    z-index: 40;
  }
  .menu {
    position: fixed;
    z-index: 41;
    min-width: 200px;
    max-width: 280px;
    padding: 5px;
    border-radius: 9px;
    background: var(--panel);
    border: 1px solid var(--rule);
    box-shadow: 0 14px 36px rgba(0, 0, 0, 0.4);
    font-size: var(--t-sm);
    outline: none;
  }
  .title {
    padding: 4px 9px 6px;
    color: var(--text-3);
    font-size: var(--t-xs);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  button {
    display: block;
    width: 100%;
    text-align: left;
    padding: 5px 9px;
    border-radius: 5px;
  }
  button:hover,
  button:focus-visible {
    background: var(--select);
    outline: none;
  }
  button:disabled {
    opacity: 0.4;
  }
  .danger {
    color: var(--danger);
  }
  hr {
    border: 0;
    border-top: 1px solid var(--rule-soft);
    margin: 4px 2px;
  }
</style>
