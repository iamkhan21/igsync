<script lang="ts">
  import * as Dialog from "$lib/components/ui/dialog";
  import * as AlertDialog from "$lib/components/ui/alert-dialog";
  import { Button } from "$lib/components/ui/button";
  import { Input } from "$lib/components/ui/input";
  import { Label } from "$lib/components/ui/label";
  import Lock from "@lucide/svelte/icons/lock";
  import { app } from "$lib/state.svelte";

  let igpUser = $state("");
  let igpPassword = $state("");
  let apiKey = $state("");
  let confirmForget = $state(false);
  let saving = $state(false);

  const s = $derived(app.settings);
  const kept = "Saved — leave empty to keep";

  // Fill the form from what's saved each time the dialog opens.
  $effect(() => {
    if (app.settingsOpen) {
      igpUser = app.settings.igpUser;
      igpPassword = apiKey = "";
    }
  });

  async function save(ev: SubmitEvent) {
    ev.preventDefault();
    saving = true;
    try {
      await app.saveSettings({ igpUser, igpPassword: igpPassword || null, apiKey: apiKey || null });
      app.settingsOpen = false;
    } catch (e) {
      app.addLog(`Error: ${e}`);
    } finally {
      saving = false;
    }
  }
</script>

<Dialog.Root bind:open={app.settingsOpen}>
  <Dialog.Content class="gap-0 p-0 sm:max-w-120">
    <Dialog.Header class="px-5 pt-4.5 pb-1">
      <Dialog.Title class="text-base">Accounts</Dialog.Title>
    </Dialog.Header>
    <form class="flex flex-col gap-4.5 px-5 pt-2 pb-5" autocomplete="off" onsubmit={save}>
      <fieldset class="flex flex-col gap-2.5">
        <legend class="mb-2 flex items-center gap-2 text-[13px] font-semibold">
          intervals.icu {#if s.hasApiKey}<span class="text-[11.5px] font-medium text-ok">connected</span>{/if}
        </legend>
        <div class="flex flex-col gap-1">
          <Label for="api-key" class="text-[12.5px] font-normal text-muted-foreground">API key — intervals.icu → Settings → Developer Settings</Label>
          <Input id="api-key" type="password" spellcheck="false" bind:value={apiKey} placeholder={s.hasApiKey ? kept : "Paste your API key"} />
        </div>
      </fieldset>
      <fieldset class="flex flex-col gap-2.5">
        <legend class="mb-2 flex items-center gap-2 text-[13px] font-semibold">
          iGPSPORT {#if s.igpUser && s.hasPassword}<span class="text-[11.5px] font-medium text-ok">connected</span>{/if}
        </legend>
        <div class="grid gap-2.5 sm:grid-cols-2">
          <div class="flex flex-col gap-1">
            <Label for="igp-user" class="text-[12.5px] font-normal text-muted-foreground">Email</Label>
            <Input id="igp-user" type="email" spellcheck="false" bind:value={igpUser} />
          </div>
          <div class="flex flex-col gap-1">
            <Label for="igp-password" class="text-[12.5px] font-normal text-muted-foreground">Password</Label>
            <Input id="igp-password" type="password" bind:value={igpPassword} placeholder={s.hasPassword ? kept : ""} />
          </div>
        </div>
      </fieldset>
      <p class="m-0 flex items-start gap-2 text-xs text-muted-foreground">
        <Lock class="mt-px size-3.75 flex-none text-ok" />
        Password and API key are kept in Windows Credential Manager. Leave a field empty to keep what's saved.
      </p>
      <div class="flex items-center justify-between gap-2">
        <Button variant="link" class="h-auto p-0 text-[12.5px] text-destructive" onclick={() => (confirmForget = true)}>Forget credentials</Button>
        <Button type="submit" size="lg" disabled={saving}>Save</Button>
      </div>
    </form>
  </Dialog.Content>
</Dialog.Root>

<AlertDialog.Root bind:open={confirmForget}>
  <AlertDialog.Content>
    <AlertDialog.Header>
      <AlertDialog.Title>Forget credentials?</AlertDialog.Title>
      <AlertDialog.Description>Removes the saved iGPSPORT password and intervals.icu API key from Windows Credential Manager.</AlertDialog.Description>
    </AlertDialog.Header>
    <AlertDialog.Footer>
      <AlertDialog.Cancel>Cancel</AlertDialog.Cancel>
      <AlertDialog.Action class="bg-destructive text-white hover:bg-destructive/90" onclick={() => { confirmForget = false; app.forgetCredentials(); }}>Forget</AlertDialog.Action>
    </AlertDialog.Footer>
  </AlertDialog.Content>
</AlertDialog.Root>
