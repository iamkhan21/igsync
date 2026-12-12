<script lang="ts">
  import { Button } from "$lib/components/ui/button";
  import Plug from "@lucide/svelte/icons/plug";
  import AlertTriangle from "@lucide/svelte/icons/alert-triangle";
  import TopBar from "$lib/components/TopBar.svelte";
  import WeekToolbar from "$lib/components/WeekToolbar.svelte";
  import StatusHeadline from "$lib/components/StatusHeadline.svelte";
  import WeekStrip from "$lib/components/WeekStrip.svelte";
  import EmptyState from "$lib/components/EmptyState.svelte";
  import ActivityBar from "$lib/components/ActivityBar.svelte";
  import SettingsDialog from "$lib/components/SettingsDialog.svelte";
  import WorkoutView from "$lib/components/WorkoutView.svelte";
  import { app } from "$lib/state.svelte";

  app.init();

  const openSettings = () => (app.settingsOpen = true);
</script>

<div class="grid h-screen grid-rows-[auto_1fr_auto]" inert={!!app.viewRow}>
  <TopBar />

  <main class="overflow-auto">
    {#if !app.configured}
      <EmptyState icon={Plug} title="Connect your accounts"
        text="Add your intervals.icu API key and iGPSPORT login to start sending planned workouts to your bike computer.">
        <Button size="lg" onclick={openSettings}>Open settings</Button>
      </EmptyState>
    {:else}
      <WeekToolbar />
      {#if app.loadError}
        <EmptyState icon={AlertTriangle} title="Couldn't load workouts" text={app.loadError}>
          <div class="flex justify-center gap-2">
            <Button variant="outline" size="lg" onclick={openSettings}>Check settings</Button>
            <Button size="lg" onclick={() => app.load(true)}>Try again</Button>
          </div>
        </EmptyState>
      {:else}
        <StatusHeadline />
        <WeekStrip />
      {/if}
    {/if}
  </main>

  <ActivityBar />
</div>

{#if app.viewRow}<WorkoutView row={app.viewRow} />{/if}
<SettingsDialog />
