import type { DraftCheck, StudyDraft, Template } from "./draft";
import type { Answer, FileView } from "./file";
import type { NumbersPage, NumbersWords, ResultPage, ResultWords, StudyPage } from "./study";
import type { About, Invited, NewGroup, Overview, Preferences, Setting } from "./types";

/**
 * What the interface asks from the core. Each call can fail with a {@link CoreError}.
 *
 * The core opens the dialogs for files, and the interface never sees a path. A `name` is only the suggestion for a new file. A call with a dialog answers `null` or `false` when the person closes it.
 */
export interface Backend {
  readonly preferences: () => Promise<Preferences>;
  readonly saveSetting: (setting: Setting) => Promise<void>;
  readonly about: () => Promise<About>;
  readonly showWindow: () => Promise<void>;
  /** Calls `onclosing` when the person closes the window while a study needs this computer. */
  readonly followClosing: (onclosing: () => void) => Promise<void>;
  readonly minimizeWindow: () => Promise<void>;
  /** Closes the app without a question. */
  readonly closeWindow: () => Promise<void>;
  /** Opens the data of the app and calls `onchange` now and after each change, or `onerror` when an answer cannot be read. */
  readonly followOverview: (
    onchange: (overview: Overview) => void,
    onerror: (error: unknown) => void,
  ) => Promise<void>;
  /** Asks the servers now, and not at the next regular time. */
  readonly look: () => Promise<void>;

  /** Reads what an invitation says, and changes nothing. */
  readonly readInvitation: (text: string) => Promise<Invited>;
  /** Joins the group and returns its identifier. */
  readonly join: (text: string) => Promise<string>;
  /** Creates the group and returns its identifier. */
  readonly createGroup: (group: NewGroup) => Promise<string>;
  /** Invites an organization and returns the invitation for it. */
  readonly invite: (group: string, name: string) => Promise<string>;
  /** Returns an invitation that nobody has used yet. */
  readonly invitation: (group: string, name: string) => Promise<string>;

  /** Asks for a place, saves a copy there and returns its key. */
  readonly makeCopy: (name: string) => Promise<string | null>;
  /** Asks for the file of a copy and returns its name. */
  readonly chooseCopy: () => Promise<string | null>;
  /** Uses the chosen copy in this installation. */
  readonly restore: (key: string) => Promise<void>;

  readonly startDraft: (group: string, template: Template) => Promise<StudyDraft>;
  readonly checkDraft: (group: string, draft: StudyDraft) => Promise<DraftCheck>;
  /** Sends the study to the group and returns its identifier. */
  readonly propose: (group: string, draft: StudyDraft) => Promise<string>;

  readonly study: (study: string) => Promise<StudyPage>;
  readonly decline: (study: string) => Promise<void>;
  readonly stop: (study: string) => Promise<void>;
  readonly start: (study: string) => Promise<void>;
  readonly withdraw: (study: string) => Promise<void>;
  readonly sentNumbers: (study: string, page: number) => Promise<NumbersPage>;
  readonly result: (study: string, page: number) => Promise<ResultPage>;
  /** Asks for a place and saves the result there. It returns whether there is a file now. */
  readonly exportResult: (study: string, name: string, words: ResultWords) => Promise<boolean>;
  /** Asks for a place and saves there what this computer sent. */
  readonly exportNumbers: (study: string, name: string, words: NumbersWords) => Promise<boolean>;

  /** Asks for a file and connects it with the study. */
  readonly openFile: (study: string) => Promise<FileView | null>;
  /** The file that is open now for a study. */
  readonly file: (study: string) => Promise<FileView | null>;
  readonly answer: (study: string, revision: number, answer: Answer) => Promise<FileView>;
  readonly plannedNumbers: (study: string, revision: number, page: number) => Promise<NumbersPage>;
  /** Takes part with exactly the numbers of this revision. */
  readonly approve: (study: string, revision: number) => Promise<void>;
}
