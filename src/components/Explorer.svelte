<script lang="ts">
  import TreeTable from "./TreeTable.svelte";
  import KindsPanel from "./KindsPanel.svelte";
  import Treemap from "./Treemap.svelte";

  let split = $state(0.5);
  let host: HTMLDivElement;

  function drag(e: PointerEvent) {
    const el = e.currentTarget as HTMLElement;
    el.setPointerCapture(e.pointerId);
    const rect = host.getBoundingClientRect();
    const move = (ev: PointerEvent) => {
      split = Math.min(0.8, Math.max(0.18, (ev.clientY - rect.top) / rect.height));
    };
    const up = () => {
      el.removeEventListener("pointermove", move);
      el.removeEventListener("pointerup", up);
    };
    el.addEventListener("pointermove", move);
    el.addEventListener("pointerup", up);
  }
</script>

<div class="explorer" bind:this={host} style:grid-template-rows="{split}fr 6px {1 - split}fr">
  <div class="top">
    <TreeTable />
    <KindsPanel />
  </div>
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="splitter" onpointerdown={drag} role="separator" aria-orientation="horizontal"></div>
  <Treemap />
</div>

<style>
  .explorer {
    flex: 1;
    display: grid;
    min-height: 0;
  }
  .top {
    display: grid;
    grid-template-columns: 1fr 300px;
    min-height: 0;
  }
  .splitter {
    cursor: row-resize;
    background: var(--panel);
    border-top: 1px solid var(--rule);
    border-bottom: 1px solid var(--rule);
  }
  .splitter:hover {
    background: var(--raised);
  }
</style>
