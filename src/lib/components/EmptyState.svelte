<script lang="ts">
  import type { Component, Snippet } from "svelte";

  let { icon: Icon, title, text, children }: { icon: Component<{ class?: string; strokeWidth?: number }>; title: string; text: string; children?: Snippet } = $props();
</script>

<div class="col-span-full mx-auto my-12 max-w-115 text-center text-muted-foreground">
  <Icon class="mx-auto size-11 text-faint" strokeWidth={1.6} />
  <h2 class="mt-3 mb-1 text-[17px] font-semibold text-foreground">{title}</h2>
  <p class="mb-4">{text}</p>
  {@render children?.()}
</div>
