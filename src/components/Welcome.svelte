<script lang="ts">
  import { app } from "../lib/state.svelte";
  import { startScan, chooseFolder } from "../lib/actions";
  import { api } from "../lib/api";
  import { bytes, shortPath } from "../lib/format";

  const disk = $derived(app.places.find((p) => p.path === "/"));
  const used = $derived(disk ? disk.total - disk.free : 0);
  const shortcuts = $derived(app.places.filter((p) => p.path !== "/"));
</script>

<section class="welcome">
  <div class="inner">
    <h1>What's filling your Mac?</h1>
    <p class="lede">
      Crawlspace measures every folder, including the ones Finder keeps out of sight: your Library, app
      containers, caches, and dotfiles.
    </p>

    {#if disk}
      <button class="disk" onclick={() => startScan("/")}>
        <div class="disk-head">
          <span class="disk-name">Scan Macintosh HD</span>
          <span class="disk-meta">{bytes(used)} used of {bytes(disk.total)}</span>
        </div>
        <div class="meter" aria-hidden="true">
          <div class="used hatch" style:width="{(used / disk.total) * 100}%"></div>
        </div>
        <span class="disk-note">The whole startup disk, system folders included</span>
      </button>
    {/if}

    <div class="others">
      {#each shortcuts as p}
        <button class="place" onclick={() => startScan(p.path)}>
          <span class="place-name">{p.label}</span>
          <span class="place-path">{shortPath(p.path, app.home)}</span>
        </button>
      {/each}
      <button class="place" onclick={chooseFolder}>
        <span class="place-name">Choose a folder…</span>
        <span class="place-path">Any folder or drive</span>
      </button>
    </div>

    {#if app.error}
      <p class="error" role="alert">{app.error}</p>
    {/if}

    {#if !app.fullDiskAccess}
      <div class="fda">
        <div>
          <strong>Mail, Messages, Safari and some app data will be skipped.</strong>
          macOS protects these folders until you give Crawlspace Full Disk Access. Turn it on in Privacy &amp;
          Security, then reopen the app.
        </div>
        <button class="btn" onclick={() => api.openFullDiskAccess()}>Open Privacy &amp; Security</button>
      </div>
    {/if}
  </div>
</section>

<style>
  .welcome {
    grid-row: 2 / 4;
    display: grid;
    place-items: center;
    padding: 40px 32px 64px;
    overflow: auto;
  }
  .inner {
    width: min(640px, 100%);
  }
  h1 {
    font-size: var(--t-xxl);
    line-height: 1.05;
    letter-spacing: -0.025em;
    font-weight: 700;
    margin: 0 0 14px;
  }
  .lede {
    font-size: var(--t-lg);
    line-height: 1.45;
    color: var(--text-2);
    margin: 0 0 36px;
    max-width: 34em;
  }
  .disk {
    display: block;
    width: 100%;
    text-align: left;
    padding: 18px 20px 16px;
    border-radius: 12px;
    background: var(--panel);
    border: 1px solid var(--rule);
  }
  .disk:hover {
    border-color: var(--select-line);
  }
  .disk-head {
    display: flex;
    justify-content: space-between;
    align-items: baseline;
    margin-bottom: 12px;
  }
  .disk-name {
    font-size: var(--t-lg);
    font-weight: 600;
  }
  .disk-meta {
    color: var(--text-2);
    font-size: var(--t-sm);
  }
  .meter {
    height: 14px;
    border-radius: 4px;
    background: var(--sunk);
    overflow: hidden;
    margin-bottom: 10px;
  }
  .used {
    height: 100%;
    background-color: var(--citrine);
    --hatch: rgba(42, 35, 16, 0.35);
  }
  .disk-note {
    font-size: var(--t-sm);
    color: var(--text-3);
  }
  .others {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(180px, 1fr));
    gap: 8px;
    margin-top: 10px;
  }
  .place {
    text-align: left;
    padding: 12px 14px;
    border-radius: 10px;
    border: 1px solid var(--rule-soft);
    background: var(--panel);
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }
  .place:hover {
    border-color: var(--rule);
    background: var(--raised);
  }
  .place-name {
    font-weight: 600;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .place-path {
    font-size: var(--t-sm);
    color: var(--text-3);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .fda {
    margin-top: 28px;
    display: flex;
    gap: 16px;
    align-items: center;
    padding: 14px 16px;
    border-radius: 10px;
    border: 1px dashed var(--rule);
    font-size: var(--t-sm);
    color: var(--text-2);
    line-height: 1.5;
  }
  .fda strong {
    display: block;
    color: var(--text);
    font-weight: 600;
    margin-bottom: 2px;
  }
  .error {
    color: var(--danger);
    font-size: var(--t-sm);
  }
</style>
