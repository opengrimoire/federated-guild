import { Channel, invoke } from "@tauri-apps/api/core";
import type { Backend } from "./backend";
import { readError } from "./errors";
import { nothing, type Schema } from "./schema";
import { ANSWERS, type Overview } from "./types";

async function ask<T>(
  command: string,
  schema: Schema<T>,
  input?: Readonly<Record<string, unknown>>,
): Promise<T> {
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
};
