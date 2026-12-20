<script lang="ts">
  import * as AlertDialog from "$lib/components/ui/alert-dialog";
  import { Button } from "$lib/components/ui/button";
  import { app } from "$lib/state.svelte";
  import type { Candidate, Preferences } from "$lib/types";
  import Trash from "@lucide/svelte/icons/trash-2";

  const formats = {
    original: ["Original name", "Sweet Spot"],
    date: ["Date + name", "23 Dec · Sweet Spot"],
    weekday: ["Weekday + name", "Wed · Sweet Spot"],
    dateWeekday: ["Date + weekday + name", "23 Dec Wed · Sweet Spot"],
    duration: ["Name + duration", "Sweet Spot · 1h 30m"],
    dateDuration: ["Date + name + duration", "23 Dec · Sweet Spot · 1h 30m"],
  };
  let prefs = $state<Preferences>({ ...app.settings.preferences });
  let rows = $state<Candidate[] | null>(null);
  let selected = $state<string[]>([]);
  let saving = $state(false);
  let message = $state("");
  let error = $state("");
  let confirm = $state<"automatic" | "remove" | null>(null);
  const changed = $derived((Object.keys(prefs) as (keyof Preferences)[]).some(k => prefs[k] !== app.settings.preferences[k]));
  const busy = $derived(saving || app.busy);
  const noCategory = $derived(!prefs.completed && !prefs.missed);

  async function save() {
    saving = true;
    error = message = "";
    try {
      await app.savePreferences({ ...prefs });
      message = "Workout settings saved.";
    } catch (e) {
      error = String(e);
    } finally {
      saving = false;
    }
  }

  async function review() {
    error = message = "";
    selected = [];
    try {
      rows = await app.reviewCleanup();
    } catch (e) {
      error = String(e);
    }
  }

  async function remove() {
    const chosen = rows?.filter(row => selected.includes(row.id)) ?? [];
    if (!chosen.length) return;
    error = message = "";
    try {
      const count = await app.removeWorkouts(chosen);
      message = count + " removed from iGPSPORT." + (count < chosen.length ? " Skipped workouts that could no longer be verified." : "");
    } catch (e) {
      error = "Cleanup stopped. Review the list again before retrying. " + e;
    } finally {
      rows = null;
      selected = [];
    }
  }
</script>

<div class="grid gap-4 px-5 pt-3 pb-5 text-sm">
  {#if rows}
    <section class="grid gap-2">
      <h3 class="font-semibold">Review old uploads</h3>
      <p class="text-xs text-muted-foreground">Only verified iGPSPORT custom workouts matching your saved filters from the past 90 days are listed.</p>
      <div class="max-h-[38vh] divide-y overflow-auto">
        {#each rows as row (row.id)}
          <label class="flex cursor-pointer items-center gap-3 py-2.5">
            <input type="checkbox" bind:group={selected} value={row.id} disabled={busy} />
            <span class="min-w-0 flex-1 truncate" title={row.title}>{row.title}<small class="block text-muted-foreground">{row.date}</small></span>
            <span class="text-xs text-muted-foreground">{row.completed ? "Completed" : "Missed"}</span>
          </label>
        {:else}
          <p class="rounded-lg bg-muted px-3 py-5 text-center">No eligible uploads found.</p>
        {/each}
      </div>
    </section>
    <div class="flex items-center justify-between">
      <Button variant="outline" disabled={busy} onclick={() => rows = null}>Back</Button>
      <Button variant="destructive" disabled={busy || !selected.length} onclick={() => confirm = "remove"}>
        <Trash />{app.cleaning ? "Removing…" : "Remove " + selected.length}
      </Button>
    </div>
  {:else}
    <fieldset disabled={busy} class="grid gap-4" onchange={() => message = error = ""}>
      <div class="grid gap-2">
        <label for="naming" class="font-semibold">Workout names on iGPSPORT</label>
        <select id="naming" bind:value={prefs.naming}>
          {#each Object.entries(formats) as [key, format]}
            <option value={key}>{format[0]}</option>
          {/each}
        </select>
        <div class="flex items-center justify-between gap-2 rounded-lg bg-muted px-3 py-2 text-[13px]">
          <span class="text-muted-foreground">Preview</span>
          <strong class="font-medium">{formats[prefs.naming][1]}</strong>
        </div>
        <p class="text-xs text-muted-foreground">Names change only when you send a workout or update. Intervals.icu keeps the original.</p>
      </div>
      <div class="grid gap-3 border-t pt-4">
        <h3 class="font-semibold">Clean up old uploads</h3>
        <div class="flex gap-6">
          <label><input type="checkbox" bind:checked={prefs.completed} /> Completed</label>
          <label><input type="checkbox" bind:checked={prefs.missed} /> Missed</label>
        </div>
        <label class="justify-between">Keep after scheduled date
          <select bind:value={prefs.days}>
            {#each [0, 1, 3, 7, 14, 30] as days}
              <option value={days}>{days === 0 ? "No delay" : days === 1 ? "1 day" : days + " days"}</option>
            {/each}
          </select>
        </label>
        <label><input type="checkbox" bind:checked={prefs.automatic} /> Remove automatically on startup</label>
        <p class="text-xs text-muted-foreground">Checks the last 90 days. Earlier app versions did not record verification details, so their uploads require manual review. Recorded rides and calendar plans stay intact.</p>
        {#if noCategory}<p class="text-xs text-destructive">Select completed or missed workouts to use cleanup.</p>{/if}
      </div>
    </fieldset>
    <div class="flex items-center justify-between">
      <Button variant="outline" disabled={busy || changed || noCategory} onclick={review}>{app.cleaning ? "Checking…" : "Review old uploads"}</Button>
      <Button disabled={!changed || busy || (prefs.automatic && noCategory)}
        onclick={() => prefs.automatic ? (confirm = "automatic") : save()}>{saving ? "Saving…" : "Save"}</Button>
    </div>
    {#if changed}<p class="text-xs text-muted-foreground">Save changes before reviewing uploads.</p>{/if}
  {/if}
  {#if message}<p role="status" class="text-xs text-ok">{message}</p>{/if}
  {#if error}<p role="alert" class="text-xs text-destructive">{error}</p>{/if}
</div>

<AlertDialog.Root open={confirm !== null} onOpenChange={(open) => { if (!open) confirm = null; }}>
  <AlertDialog.Content>
    <AlertDialog.Header>
      <AlertDialog.Title>{confirm === "automatic" ? "Enable automatic removal?" : "Remove " + selected.length + " from iGPSPORT?"}</AlertDialog.Title>
      <AlertDialog.Description>
        {#if confirm === "automatic"}
          Each time igsync starts, it will delete matching custom workouts without asking again.
        {:else}
          The selected custom workouts will be deleted from your iGPSPORT account.
        {/if}
        This cannot be undone.
      </AlertDialog.Description>
    </AlertDialog.Header>
    <AlertDialog.Footer>
      <AlertDialog.Cancel>Cancel</AlertDialog.Cancel>
      {#if confirm === "automatic"}
        <AlertDialog.Action onclick={save}>Enable and save</AlertDialog.Action>
      {:else}
        <AlertDialog.Action class="bg-destructive text-white" onclick={remove}>Remove workouts</AlertDialog.Action>
      {/if}
    </AlertDialog.Footer>
  </AlertDialog.Content>
</AlertDialog.Root>

<style>
  label { display: flex; align-items: center; gap: 0.5rem; }
  select { padding: 0.45rem 0.6rem; border: 1px solid var(--border); background: var(--background); border-radius: 0.5rem; }
  input { accent-color: var(--primary); width: 1rem; height: 1rem; }
</style>
