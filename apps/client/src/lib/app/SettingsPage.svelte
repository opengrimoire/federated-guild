<script lang="ts">
  import {
    type About,
    type Backend,
    type Fault,
    faultOf,
    type Language,
    LANGUAGES,
    type Theme,
    THEMES,
  } from "$lib/backend";
  import Notice from "$lib/parts/Notice.svelte";
  import Segmented from "$lib/parts/Segmented.svelte";
  import { words } from "$lib/texts/index.svelte";
  import { faultSentence } from "$lib/texts/sentences";
  import { preferences } from "./preferences.svelte";

  interface Props {
    backend: Backend;
  }

  const { backend }: Props = $props();

  let about = $state.raw<About>();
  let problem = $state.raw<Fault | "other">();

  const t = $derived(words.t.settings);

  async function ask(): Promise<void> {
    try {
      about = await backend.about();
    } catch (error) {
      problem = faultOf(error) ?? "other";
    }
  }

  void ask();
</script>

<div>
  <h1 class="text-title font-semibold">{words.t.areas.settings}</h1>
  <dl class="mt-6 grid max-w-2xl items-center gap-x-8 gap-y-2 sm:grid-cols-[8rem_1fr] sm:gap-y-6">
    <dt class="text-text-2">{t.theme}</dt>
    <dd class="max-sm:mb-4">
      <Segmented
        label={t.theme}
        options={THEMES.map((value) => ({ value, label: t.themes[value] }))}
        value={preferences.theme}
        onselect={(theme: Theme) => void preferences.chooseTheme(theme)}
      />
    </dd>
    <dt class="text-text-2">{t.language}</dt>
    <dd class="max-sm:mb-4">
      <Segmented
        label={t.language}
        options={LANGUAGES.map((value) => ({ value, label: t.languages[value] }))}
        value={words.language}
        onselect={(language: Language) => void preferences.chooseLanguage(language)}
      />
    </dd>
    {#if about}
      <dt class="text-text-2">{t.data}</dt>
      <dd class="break-all max-sm:mb-4">{about.folder}</dd>
      <dt class="text-text-2">{t.key}</dt>
      <dd class="max-sm:mb-4">{t.keys[about.key]}</dd>
      <dt class="text-text-2">{t.version}</dt>
      <dd>{about.version}</dd>
    {/if}
  </dl>
  {#if problem}
    <div class="mt-8"><Notice>{faultSentence(problem, words)}</Notice></div>
  {/if}
  {#if preferences.trouble}
    <div class="mt-8"><Notice>{t.troubles[preferences.trouble]}</Notice></div>
  {/if}
</div>
