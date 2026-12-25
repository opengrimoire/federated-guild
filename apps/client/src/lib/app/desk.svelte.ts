import { type Backend, type Fault, faultOf, type Group, type Overview, type StudyLine } from "$lib/backend";

/** Milliseconds between two looks at the clock. */
const TICK = 30_000;

/** The time to decide can end between two messages of the core. */
export function atTime(study: StudyLine, now: number): StudyLine {
  if (study.situation.state !== "proposed" || now < study.deadline) return study;
  return { ...study, situation: { state: "missed" }, can_decide: false };
}

/** The groups and studies that the core sends, and the problems that go on. */
export class Desk {
  /** Nothing until the first answer. */
  overview = $state.raw<Overview>();
  /** Why the data of the app is not open. */
  problem = $state.raw<Fault | "other">();
  isOpening = $state(false);
  /** The time now, in seconds since 1970. */
  now = $state(Math.floor(Date.now() / 1000));
  readonly #backend: Backend;

  constructor(backend: Backend) {
    this.#backend = backend;
  }

  readonly groups: readonly Group[] = $derived(this.overview?.groups ?? []);
  readonly studies: readonly StudyLine[] = $derived(
    (this.overview?.studies ?? []).map((study) => atTime(study, this.now)),
  );
  /** Studies that wait for a decision of the person. */
  readonly undecided: number = $derived(
    this.studies.filter(({ situation }) => situation.state === "proposed").length,
  );

  /** Opens the data. A person can try it again after a problem. */
  async open(): Promise<void> {
    if (this.isOpening) return;
    this.isOpening = true;
    try {
      await this.#backend.followOverview(
        (overview) => {
          this.overview = overview;
          this.problem = undefined;
        },
        (error) => {
          this.#fail(error);
        },
      );
    } catch (error) {
      this.#fail(error);
    } finally {
      this.isOpening = false;
    }
  }

  #fail(error: unknown): void {
    this.problem = faultOf(error) ?? "other";
  }

  /** Asks the servers now, for example when the person comes back to the window. */
  async look(): Promise<void> {
    if (!this.overview) return;
    try {
      await this.#backend.look();
    } catch (error) {
      this.#fail(error);
    }
  }

  /** Follows the clock until the returned function is called. */
  watchClock(): () => void {
    const timer = setInterval(() => {
      this.now = Math.floor(Date.now() / 1000);
    }, TICK);
    return () => {
      clearInterval(timer);
    };
  }

  groupOf(study: StudyLine): Group | undefined {
    return this.groups.find(({ id }) => id === study.group);
  }
}
