<script lang="ts">
  import { Button } from "$lib/components/ui/button";
  import ChevronUp from "@lucide/svelte/icons/chevron-up";
  import RotateCw from "@lucide/svelte/icons/rotate-cw";
  import { app, type Health } from "$lib/state.svelte";
  import { ago } from "$lib/format";
  import { cn } from "$lib/utils";

  let open = $state(false);
  let drawer = $state<HTMLPreElement | null>(null);

  // Keep the newest line in view.
  $effect(() => {
    app.log.length;
    if (drawer) drawer.scrollTop = drawer.scrollHeight;
  });

  const igpOn = $derived(!!(app.settings.igpUser && app.settings.hasPassword));
  // A saved login that hasn't been tried yet is "unknown"; a missing one is an error to fix.
  const icu = $derived<Health>(app.settings.hasApiKey ? app.health.icu : "error");
  const igp = $derived<Health>(igpOn ? app.health.igp : "error");
  const DOT = { ok: "bg-ok", error: "bg-destructive", unknown: "bg-faint" };
  const TIP = { ok: "Connected", error: "Not connected — open Settings", unknown: "Not checked yet" };
</script>

{#snippet pill(h: Health, label: string)}
  <button
    class={cn(
      "inline-flex max-w-60 items-center gap-1.5 rounded-full border bg-muted px-2.5 py-0.5 text-xs text-muted-foreground hover:text-foreground",
      h === "error" && "border-destructive/30 bg-destructive-soft text-destructive hover:text-destructive",
    )}
    title="{label}: {TIP[h]}"
    onclick={() => (app.settingsOpen = true)}
  >
    <span class={cn("size-1.75 flex-none rounded-full", DOT[h])}></span>
    <span class="truncate">{label}</span>
  </button>
{/snippet}

<div>
  {#if open}
    <pre id="drawer" bind:this={drawer}
      class="m-0 max-h-[34vh] overflow-auto border-t bg-muted px-6 pt-2.5 pb-3.5 font-mono text-xs leading-relaxed whitespace-pre-wrap text-muted-foreground">{#each app.log as l, i (i)}{l.time}  <b class="font-normal text-foreground">{l.text}</b>{"\n"}{/each}</pre>
  {/if}
  <footer class="flex items-center gap-3 border-t bg-card py-2 pr-3 pl-6">
    <button
      class="flex min-w-0 flex-1 items-center gap-2 text-left text-xs text-muted-foreground hover:text-foreground"
      aria-expanded={open} aria-controls="drawer" title="Show activity log"
      onclick={() => (open = !open)}
    >
      <ChevronUp class={cn("size-3.5 flex-none transition-transform", open && "rotate-180")} />
      <span class="truncate">{app.status}</span>
    </button>
    <div class="flex min-w-0 items-center gap-1.5">
      {@render pill(icu, "intervals.icu")}
      {@render pill(igp, app.settings.igpUser ? `iGPSPORT · ${app.settings.igpUser}` : "iGPSPORT")}
    </div>
    {#if app.checkedAt}
      <span class="hidden text-xs whitespace-nowrap text-muted-foreground min-[760px]:inline">checked {ago(app.checkedAt, app.now)}</span>
    {/if}
    <Button variant="ghost" size="icon-sm" class="text-muted-foreground" title="Refresh now — weeks are kept for 5 minutes" aria-label="Refresh now"
      disabled={app.busy || !app.configured} onclick={() => app.load(true)}>
      <RotateCw class={cn(app.busy && "animate-spin")} />
    </Button>
  </footer>
</div>
