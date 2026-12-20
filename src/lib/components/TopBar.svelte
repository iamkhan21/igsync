<script lang="ts">
  import { Button } from "$lib/components/ui/button";
  import Settings from "@lucide/svelte/icons/settings";
  import { app } from "$lib/state.svelte";
  import { invoke, isTauri } from "@tauri-apps/api/core";
  import { onMount } from "svelte";
  import * as AlertDialog from "$lib/components/ui/alert-dialog";

  let next = $state<string | null>(null);
  let checking = $state(false);
  let confirm = $state(false);
  let message = $state("");

  async function check(manual = false) {
    checking = true;
    message = "";
    try {
      next = await invoke<string | null>("check_update");
      if (manual && !next) message = "Up to date";
    } catch (error) {
      if (manual) message = String(error);
    } finally {
      checking = false;
    }
  }

  async function install() {
    if (!next || app.busy) return;
    app.installing = true;
    message = "Downloading and verifying update…";
    try {
      await invoke("install_update", { version: next });
      message = "Installer started";
    } catch (error) {
      message = String(error);
      next = null;
    } finally {
      app.installing = false;
    }
  }

  onMount(() => { if (isTauri()) void check(); });
</script>

<header class="flex items-center gap-2.5 border-b bg-card px-6 py-3">
  <svg class="size-6.5" viewBox="0 0 1024 1024" aria-hidden="true">
    <rect width="1024" height="1024" rx="220" fill="#e8590c" />
    <polyline points="170,640 300,640 300,470 420,470 420,330 560,330 560,560 680,560 680,400 854,400" fill="none" stroke="#fff" stroke-width="70" stroke-linejoin="round" stroke-linecap="round" />
  </svg>
  <span class="text-[15px] font-semibold">igsync</span>
  <span class="flex-1"></span>
  <span role="status" class="text-xs text-muted-foreground">{message}</span>
  {#if isTauri() && !app.installing}
    <Button variant={next ? "default" : "ghost"} size="sm" disabled={checking || (!!next && app.busy)}
      onclick={() => next ? (confirm = true) : check(true)}>
      {next ? `Update to ${next}` : checking ? "Checking…" : "Check for updates"}
    </Button>
  {/if}
  <Button disabled={app.installing} variant="outline" size="icon-lg" class="text-muted-foreground" title="Settings" aria-label="Settings" onclick={() => (app.settingsOpen = true)}>
    <Settings class="size-4.5" />
  </Button>
</header>

<AlertDialog.Root bind:open={confirm}>
  <AlertDialog.Content>
    <AlertDialog.Header>
      <AlertDialog.Title>Install igsync {next}?</AlertDialog.Title>
      <AlertDialog.Description>igsync will download and verify the update, then close to run the Windows installer.</AlertDialog.Description>
    </AlertDialog.Header>
    <AlertDialog.Footer>
      <AlertDialog.Cancel>Later</AlertDialog.Cancel>
      <AlertDialog.Action disabled={app.busy} onclick={install}>Install update</AlertDialog.Action>
    </AlertDialog.Footer>
  </AlertDialog.Content>
</AlertDialog.Root>
