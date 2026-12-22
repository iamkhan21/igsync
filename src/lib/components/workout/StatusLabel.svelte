<script lang="ts">
  import Check from "@lucide/svelte/icons/check";
  import LoaderCircle from "@lucide/svelte/icons/loader-circle";
  import X from "@lucide/svelte/icons/x";
  import { app } from "$lib/state.svelte";
  import { cn } from "$lib/utils";
  import type { PlannedRow } from "$lib/types";

  let { row }: { row: PlannedRow } = $props();
  const state = $derived(app.stateOf(row));
</script>

<!-- The small status line at the top of a card. -->
<span class={cn(
  "inline-flex items-center gap-1.5 text-[11px] font-semibold",
  ({ new: "text-primary-text", changed: "text-warn", on_igpsport: "text-ok", done: "text-ok", completed: "text-ok", failed: "text-destructive", no_steps: "text-warn", unconvertible: "text-warn" } as Record<string, string>)[state] ?? "text-muted-foreground",
)}>
  {#if state === "new"}
    <span class="size-2 rounded-full border-2 border-current"></span>New
  {:else if state === "changed"}
    <span class="size-2 rounded-full bg-changed"></span>Changed
  {:else if state === "on_igpsport" || state === "done"}
    <Check class="size-3" strokeWidth={3} />{state === "done" ? "Sent" : "On bike"}
  {:else if state === "uploading"}
    <LoaderCircle class="size-3 animate-spin" strokeWidth={3} />Sending
  {:else if state === "failed"}
    <X class="size-3" strokeWidth={3} />Failed
  {:else if state === "skipped"}
    <span class="size-2 rounded-full border-2 border-dashed border-current"></span>Skipped
  {:else if state === "completed"}
    <Check class="size-3" strokeWidth={3} />Done
  {:else if state === "missed"}
    <span class="size-2 rounded-full border-2 border-current"></span>Missed
  {:else if state === "no_steps"}
    No steps
  {:else if state === "unconvertible"}
    Can't send
  {:else}
    Not a ride
  {/if}
</span>
