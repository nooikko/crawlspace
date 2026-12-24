<script lang="ts">
  import type { Snippet } from "svelte";
  let { title, figure, children }: { title: string; figure?: string; children?: Snippet } = $props();
</script>

<header class="vh">
  <div>
    <h1>{title}</h1>
    {#if children}<div class="sub">{@render children()}</div>{/if}
  </div>
  {#if figure}<div class="fig">{figure}</div>{/if}
</header>

<style>
  .vh {
    display: flex;
    justify-content: space-between;
    align-items: flex-end;
    gap: 24px;
    padding: 22px 20px 16px;
    border-bottom: 1px solid var(--rule);
  }
  h1 {
    font-size: var(--t-xl);
    font-weight: 700;
    letter-spacing: -0.02em;
    margin: 0 0 4px;
    line-height: 1.1;
  }
  .sub {
    color: var(--text-2);
    font-size: var(--t-md);
    max-width: 62ch;
    line-height: 1.5;
  }
  .fig {
    font-size: var(--t-xl);
    font-weight: 700;
    letter-spacing: -0.02em;
    white-space: nowrap;
  }
</style>
