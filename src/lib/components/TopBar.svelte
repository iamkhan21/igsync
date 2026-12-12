<script lang="ts">
  import { Button } from "$lib/components/ui/button";
  import Settings from "@lucide/svelte/icons/settings";
  import { app } from "$lib/state.svelte";
</script>

<header class="flex items-center gap-2.5 border-b bg-card px-6 py-3">
  <svg class="size-6.5" viewBox="0 0 1024 1024" aria-hidden="true">
    <rect width="1024" height="1024" rx="220" fill="#e8590c" />
    <polyline points="170,640 300,640 300,470 420,470 420,330 560,330 560,560 680,560 680,400 854,400" fill="none" stroke="#fff" stroke-width="70" stroke-linejoin="round" stroke-linecap="round" />
  </svg>
  <span class="text-[15px] font-semibold">igsync</span>
  <span class="flex-1"></span>
  <Button variant="outline" size="icon-lg" class="text-muted-foreground" title="Settings" aria-label="Settings" onclick={() => (app.settingsOpen = true)}>
    <Settings class="size-4.5" />
  </Button>
</header>
