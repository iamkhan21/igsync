<script lang="ts">
  import { app } from "$lib/state.svelte";
  import { cn } from "$lib/utils";
</script>

<!-- Always there and always clickable: navigation, not data. -->
<div class="mx-auto flex w-full max-w-330 items-center gap-3 px-6 pt-5">
  <div class="inline-flex rounded-lg border bg-muted p-0.5" role="group" aria-label="Week">
    {#each [[0, "This week"], [1, "Next week"]] as const as [o, label] (o)}
      <button
        class={cn(
          "h-7 rounded-md px-3 text-[12.5px] font-medium text-muted-foreground transition-colors hover:text-foreground",
          app.weekOffset === o && "bg-card text-foreground shadow-sm",
        )}
        aria-pressed={app.weekOffset === o}
        onclick={() => app.showWeek(o)}
        onpointerenter={() => app.prefetchWeek(o)}
        onfocus={() => app.prefetchWeek(o)}
      >{label}</button>
    {/each}
  </div>
  <span class="num text-[13px] text-muted-foreground">{app.rangeLabel}</span>
</div>
