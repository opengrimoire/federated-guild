import { type Fault, faultOf } from "$lib/backend";

/** Work that a person starts with a button: whether it runs, and why it did not work. */
export class Action {
  isRunning = $state(false);
  problem = $state.raw<Fault | "other">();

  /** Runs the work once, also with a double press. It returns whether it worked. */
  async run(work: () => Promise<unknown>): Promise<boolean> {
    if (this.isRunning) return false;
    this.isRunning = true;
    this.problem = undefined;
    try {
      await work();
      return true;
    } catch (error) {
      this.problem = faultOf(error) ?? "other";
      return false;
    } finally {
      this.isRunning = false;
    }
  }
}

/** Something that the core answers, and that a page asks for again when it changes. Only the last question counts. */
export class Answer<T> {
  value = $state.raw<T>();
  problem = $state.raw<Fault | "other">();
  #asked = 0;

  /** Asks, and keeps the earlier value until the new one is here. */
  async ask(question: () => Promise<T>): Promise<void> {
    this.#asked += 1;
    const asked = this.#asked;
    try {
      const value = await question();
      if (asked !== this.#asked) return;
      this.value = value;
      this.problem = undefined;
    } catch (error) {
      if (asked === this.#asked) this.problem = faultOf(error) ?? "other";
    }
  }

  /** Takes a value that another call returned. */
  set(value: T | undefined): void {
    this.#asked += 1;
    this.value = value;
    this.problem = undefined;
  }
}
