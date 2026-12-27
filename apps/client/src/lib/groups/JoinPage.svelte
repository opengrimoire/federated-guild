<script lang="ts">
  import Page from "$lib/app/Page.svelte";
  import type { Shell } from "$lib/app/shell";
  import { words } from "$lib/texts/index.svelte";
  import JoinForm from "./JoinForm.svelte";

  interface Props {
    app: Shell;
  }

  const { app }: Props = $props();
</script>

<Page {app} title={words.t.join.title} isStep>
  <div class="mt-6"><JoinForm {app} /></div>
</Page>
