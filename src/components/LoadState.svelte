<script lang="ts">
  /** Stands in for content that is still loading or couldn't be loaded. */
  let { failed, retry }: { failed: boolean; retry: () => void } = $props();
</script>

{#if failed}
  <div class="state" role="alert">
    <span>Couldn't load this.</span>
    <button class="btn" onclick={retry}>Try again</button>
  </div>
{:else}
  <div class="state wait" role="status">Loading…</div>
{/if}

<style>
  .state {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 12px;
    padding: 24px 20px;
    color: var(--text-2);
  }
  /* Most loads are too quick for the text to be more than a flash. */
  .wait {
    animation: wait 0.3s step-end;
  }
  @keyframes wait {
    from {
      opacity: 0;
    }
  }
</style>
