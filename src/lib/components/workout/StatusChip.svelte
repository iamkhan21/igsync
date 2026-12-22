<script lang="ts">
  import { Badge, type BadgeVariant } from "$lib/components/ui/badge";
  import Check from "@lucide/svelte/icons/check";
  import LoaderCircle from "@lucide/svelte/icons/loader-circle";
  import X from "@lucide/svelte/icons/x";
  import { app } from "$lib/state.svelte";
  import type { PlannedRow } from "$lib/types";

  let { row }: { row: PlannedRow } = $props();

  const CHIP: Record<string, { label: string; variant: BadgeVariant; icon?: typeof Check }> = {
    new: { label: "New", variant: "accent" },
    changed: { label: "Changed", variant: "warn" },
    on_igpsport: { label: "On bike", variant: "ok", icon: Check },
    skipped: { label: "Skipped", variant: "muted" },
    completed: { label: "Done", variant: "ok", icon: Check },
    missed: { label: "Missed", variant: "muted" },
    no_steps: { label: "No steps", variant: "warn" },
    unconvertible: { label: "Can't send", variant: "warn" },
    unsupported: { label: "Not a ride", variant: "muted" },
    uploading: { label: "Sending", variant: "muted", icon: LoaderCircle },
    done: { label: "Sent", variant: "ok", icon: Check },
    failed: { label: "Failed", variant: "destructive", icon: X },
  };

  const state = $derived(app.stateOf(row));
  const chip = $derived(CHIP[state] ?? { label: state, variant: "muted" as const });
  const title = $derived(
    row.status === "no_steps" ? "This workout has no structured steps in intervals.icu"
    : row.status === "unconvertible" ? (row.problem ?? undefined)
    : row.status === "unsupported" ? "iGPSPORT custom workouts are bike-only"
    : undefined,
  );
</script>

<Badge variant={chip.variant} {title} class={state === "uploading" ? "text-foreground" : ""}>
  {#if chip.icon}
    <chip.icon class={state === "uploading" ? "animate-spin" : ""} strokeWidth={2.4} />
  {/if}
  {chip.label}
</Badge>
