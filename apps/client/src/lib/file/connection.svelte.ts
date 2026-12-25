import { Answer } from "$lib/app/action.svelte";
import type { Backend } from "$lib/backend";
import type { Answer as Choice, FileView } from "$lib/backend/file";

/** The file of one study, and the choices of the person about it. */
export class Connection {
  /** Choices that the core did not answer yet. */
  waiting = $state(0);
  readonly #backend: Backend;
  readonly #study: string;
  readonly #file = new Answer<FileView | null>();
  #last: Promise<unknown> = Promise.resolve();

  constructor(backend: Backend, study: string) {
    this.#backend = backend;
    this.#study = study;
  }

  /** The file as the core understands it now. `null` means that there is none, and nothing that the core did not answer. */
  readonly file: FileView | null | undefined = $derived.by(() => this.#file.value);
  readonly problem = $derived.by(() => this.#file.problem);

  load(): Promise<void> {
    return this.#file.ask(() => this.#backend.file(this.#study));
  }

  /** Takes a file that the person opened. */
  open(file: FileView): void {
    this.#file.set(file);
  }

  /** Sends a choice after the ones before it, because each one changes what the next one starts from. The choice sees the newest file. */
  choose(choice: (file: FileView) => Choice | undefined): Promise<void> {
    const work = this.#last.then(() => this.#send(choice));
    this.#last = work;
    return work;
  }

  /**
   * Gives an answer to every text that a finding names. The core sends the texts in parts, so one answer can bring more of them.
   *
   * It reads only the state of this object. The values of a page that is gone never change, so a loop over them would not end.
   */
  async chooseForTexts(
    textsIn: (file: FileView) => readonly string[],
    choice: (file: FileView, texts: readonly string[]) => Choice | undefined,
  ): Promise<void> {
    let last: string | undefined;
    for (;;) {
      const file = this.#file.value;
      const first = file ? textsIn(file)[0] : undefined;
      // The same text again means that the answer changed nothing.
      if (first === undefined || first === last) return;
      last = first;
      await this.choose((newest) => choice(newest, textsIn(newest)));
      if (this.#file.problem !== undefined) return;
    }
  }

  async #send(choice: (file: FileView) => Choice | undefined): Promise<void> {
    const file = this.#file.value;
    const answer = file && choice(file);
    if (!answer) return;
    this.waiting += 1;
    await this.#file.ask(() => this.#backend.answer(this.#study, file.revision, answer));
    this.waiting -= 1;
    const { problem } = this.#file;
    // Somebody else changed the file or the study, so the page starts again from what the core has.
    if (typeof problem === "object" && problem.code === "changed") await this.load();
  }
}
