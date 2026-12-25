import { type ChildProcess, spawn } from "node:child_process";
import { createInterface } from "node:readline";
import type { Page } from "@playwright/test";

export type Scenario = "region" | "shops" | "offices";
export type Role = "member" | "administrator";

type Json = Readonly<Record<string, unknown>>;
type Told = { readonly answer: unknown } | { readonly fault: unknown };

/** Commands of the window. A page in a browser has none. */
const WINDOW = new Set(["show_window", "follow_closing", "minimize_window", "close_window"]);

function program(): string {
  const target = process.env["CARGO_TARGET_DIR"] ?? "../../target";
  return `${target}/debug/guild-lab`;
}

function isObject(value: unknown): value is Json {
  return typeof value === "object" && value !== null;
}

/** The real core with a server and 19 simulated organizations, in place of the core of the desktop app. */
export class Core {
  /** The file of the person. */
  readonly file: string;
  /** The text to join the group. An administrator has none. */
  readonly invitation: string | null;
  /** What the next dialog for a file gives. `null` closes it. */
  path: string | null = null;
  readonly #program: ChildProcess;
  readonly #waiting = new Map<number, (told: Told) => void>();
  #calls = 0;
  #onoverview: ((overview: unknown) => void) | undefined;

  private constructor(started: ChildProcess, ready: Json) {
    this.#program = started;
    this.file = String(ready["file"]);
    this.invitation = typeof ready["invitation"] === "string" ? ready["invitation"] : null;
  }

  static start(scenario: Scenario, role: Role): Promise<Core> {
    const started = spawn(program(), ["bridge", scenario, "--role", role], {
      stdio: ["pipe", "pipe", "inherit"],
    });
    return new Promise((resolve, reject) => {
      let core: Core | undefined;
      started.on("error", reject);
      started.on("exit", () => {
        reject(new Error("The core ended before it was ready"));
      });
      createInterface({ input: started.stdout }).on("line", (line) => {
        // The server also writes here.
        if (!line.startsWith("{")) return;
        const told: unknown = JSON.parse(line);
        if (!isObject(told)) return;
        if (core) {
          core.#read(told);
        } else {
          core = new Core(started, told);
          resolve(core);
        }
      });
    });
  }

  #read(told: Json): void {
    if ("overview" in told) {
      this.#onoverview?.(told["overview"]);
      return;
    }
    const id = Number(told["id"]);
    this.#waiting.get(id)?.("fault" in told ? { fault: told["fault"] } : { answer: told["answer"] });
    this.#waiting.delete(id);
  }

  #ask(command: string, input: Json): Promise<Told> {
    this.#calls += 1;
    const id = this.#calls;
    return new Promise((resolve) => {
      this.#waiting.set(id, resolve);
      this.#program.stdin?.write(`${JSON.stringify({ id, command, input, path: this.path })}\n`);
    });
  }

  /** Connects a page before it opens. The page finds the same functions that the desktop app gives it. */
  async attach(page: Page): Promise<void> {
    await page.exposeFunction("askCore", async (command: string, text: string): Promise<Told> => {
      if (WINDOW.has(command)) return { answer: null };
      const input: unknown = JSON.parse(text);
      if (!isObject(input)) throw new Error(`${command} has no input`);
      if (command === "follow_overview") {
        const channel = Number(String(input["channel"]).split(":")[1]);
        let index = 0;
        this.#onoverview = (message) => {
          const next = { channel, content: { index, message } };
          index += 1;
          // The page can be closed already.
          void page
            .evaluate(({ channel, content }) => {
              window.__TAURI_INTERNALS__.runCallback(channel, content);
            }, next)
            .catch(() => undefined);
        };
        return this.#ask(command, {});
      }
      return this.#ask(command, input);
    });
    await page.addInitScript(() => {
      const callbacks = new Map<number, (content: unknown) => void>();
      window.__TAURI_INTERNALS__ = {
        transformCallback(callback) {
          const id = callbacks.size + 1;
          callbacks.set(id, callback);
          return id;
        },
        unregisterCallback(id) {
          callbacks.delete(id);
        },
        runCallback(id, content) {
          callbacks.get(id)?.(content);
        },
        async invoke(command, input) {
          const told = await window.askCore(command, JSON.stringify(input ?? {}));
          // The desktop app also throws a value and not an error.
          if ("fault" in told) throw told.fault;
          return told.answer;
        },
      };
    });
  }

  /** Ends the core, which removes its data. */
  async stop(): Promise<void> {
    const ended = new Promise((resolve) => this.#program.once("exit", resolve));
    this.#program.stdin?.end();
    await ended;
  }
}

declare global {
  interface Window {
    __TAURI_INTERNALS__: {
      transformCallback: (callback: (content: unknown) => void) => number;
      unregisterCallback: (id: number) => void;
      runCallback: (id: number, content: unknown) => void;
      invoke: (command: string, input?: unknown) => Promise<unknown>;
    };
    askCore: (command: string, input: string) => Promise<Told>;
  }
}
