import { Channel, invoke } from "@tauri-apps/api/core";
import { ANSWERS } from "./answers";
import type { Backend } from "./backend";
import { readError } from "./errors";
import { boolean, nothing, nullable, type Schema, string } from "./schema";
import { identifier, type Overview } from "./types";

type Input = Readonly<Record<string, unknown>>;

async function ask<T>(command: string, schema: Schema<T>, input?: Input): Promise<T> {
  let answer: unknown;
  try {
    answer = await invoke<unknown>(command, input);
  } catch (thrown) {
    throw readError(thrown);
  }
  return schema(answer, command);
}

/** The core inside the desktop app. */
export const tauriBackend: Backend = {
  preferences: () => ask("preferences", ANSWERS.preferences),
  saveSetting: (setting) => ask("save_setting", nothing, { setting }),
  about: () => ask("about", ANSWERS.about),
  showWindow: () => ask("show_window", nothing),
  followClosing: (onclosing) => {
    const channel = new Channel<unknown>(() => {
      onclosing();
    });
    return ask("follow_closing", nothing, { channel });
  },
  minimizeWindow: () => ask("minimize_window", nothing),
  closeWindow: () => ask("close_window", nothing),
  followOverview: (onchange, onerror) => {
    const channel = new Channel<unknown>((answer) => {
      let overview: Overview;
      try {
        overview = ANSWERS.overview(answer, "overview");
      } catch (error) {
        onerror(error);
        return;
      }
      onchange(overview);
    });
    return ask("follow_overview", nothing, { channel });
  },
  look: () => ask("look", nothing),

  readInvitation: (text) => ask("read_invitation", ANSWERS.invited, { text }),
  join: (text) => ask("join", identifier, { text }),
  createGroup: (group) => ask("create_group", identifier, { group }),
  invite: (group, name) => ask("invite", string, { group, name }),
  invitation: (group, name) => ask("invitation", string, { group, name }),

  makeCopy: (name) => ask("make_copy", nullable(string), { name }),
  chooseCopy: () => ask("choose_copy", nullable(string)),
  restore: (key) => ask("restore", nothing, { key }),

  startDraft: (group, template) => ask("start_draft", ANSWERS.draft, { group, template }),
  checkDraft: (group, draft) => ask("check_draft", ANSWERS.draft_check, { group, draft }),
  propose: (group, draft) => ask("propose", identifier, { group, draft }),

  study: (study) => ask("study", ANSWERS.study, { study }),
  decline: (study) => ask("decline", nothing, { study }),
  stop: (study) => ask("stop", nothing, { study }),
  start: (study) => ask("start", nothing, { study }),
  withdraw: (study) => ask("withdraw", nothing, { study }),
  sentNumbers: (study, page) => ask("sent_numbers", ANSWERS.numbers, { study, page }),
  result: (study, page) => ask("result", ANSWERS.result, { study, page }),
  exportResult: (study, name, words) => ask("export_result", boolean, { study, name, words }),
  exportNumbers: (study, name, words) => ask("export_numbers", boolean, { study, name, words }),

  openFile: (study) => ask("open_file", nullable(ANSWERS.file), { study }),
  file: (study) => ask("file", nullable(ANSWERS.file), { study }),
  answer: (study, revision, answer) => ask("answer", ANSWERS.file, { study, revision, answer }),
  plannedNumbers: (study, revision, page) =>
    ask("planned_numbers", ANSWERS.numbers, { study, revision, page }),
  approve: (study, revision) => ask("approve", nothing, { study, revision }),
};
