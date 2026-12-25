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
      el.removeEventListener("lostpointercapture", up);
    };
    el.addEventListener("pointermove", move);
    // Also fires when the drag is interrupted, unlike pointerup.
    el.addEventListener("lostpointercapture", up);
  }

  function onKey(e: KeyboardEvent) {
    if (e.key !== "ArrowUp" && e.key !== "ArrowDown") return;
    e.preventDefault();
    split = Math.min(0.8, Math.max(0.18, split + (e.key === "ArrowUp" ? -0.04 : 0.04)));
  }
</script>

<div class="explorer" bind:this={host} style:grid-template-rows="{split}fr 6px {1 - split}fr">
  <div class="top">
    <TreeTable />
    <KindsPanel />
  </div>
  <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
  <div
    class="splitter"
    onpointerdown={drag}
    onkeydown={onKey}
    role="separator"
    tabindex="0"
    aria-orientation="horizontal"
    aria-label="Resize the treemap"
    aria-valuenow={Math.round(split * 100)}
    aria-valuemin={18}
    aria-valuemax={80}
  ></div>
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
