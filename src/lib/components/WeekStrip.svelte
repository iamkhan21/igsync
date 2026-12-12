<script lang="ts">
  import { Skeleton } from "$lib/components/ui/skeleton";
  import WorkoutCard from "./workout/WorkoutCard.svelte";
  import { app } from "$lib/state.svelte";
  import { cn } from "$lib/utils";
</script>

<!-- Seven day columns on a wide window; one row per day when it's narrow. -->
<div class="mx-auto grid w-full max-w-330 gap-2.5 px-6 pb-6 min-[900px]:grid-cols-7 min-[900px]:items-start">
  {#each app.week as day (day.iso)}
    {@const list = app.byDay.get(day.iso) ?? []}
    <div class="flex min-w-0 flex-col gap-2 max-[899px]:grid max-[899px]:grid-cols-[64px_1fr] max-[899px]:items-start">
      <div class={cn("flex items-baseline gap-1.5 px-0.5 text-xs text-muted-foreground max-[899px]:flex-col max-[899px]:gap-0 max-[899px]:pt-2", day.today && "text-primary-text")}>
        <b class={cn("num text-lg font-semibold", day.today ? "text-primary-text" : day.past ? "text-muted-foreground" : "text-foreground")}>{day.date.getDate()}</b>
        {day.today ? "Today" : day.date.toLocaleDateString(undefined, { weekday: "short" })}
      </div>
      <div class="flex flex-col gap-2 max-[899px]:grid max-[899px]:grid-cols-[repeat(auto-fill,minmax(200px,1fr))]">
        {#if app.loading && !app.rows.length}
          <Skeleton class="h-37.5 rounded-lg" />
        {:else if list.length}
          {#each list as row (row.eventId)}<WorkoutCard {row} />{/each}
        {:else}
          <div class={cn("grid h-37.5 place-items-center rounded-lg border border-dashed text-xs text-muted-foreground max-[899px]:h-12", day.past && "opacity-60")}>Rest day</div>
        {/if}
      </div>
    </div>
  {/each}
</div>
