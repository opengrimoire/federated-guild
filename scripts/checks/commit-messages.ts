import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";

const FORMAT =
  /^(?:feat|fix|refactor|ci|docs|build|test|chore|style|perf|revert)(?:\([a-z0-9-]+\))?: \S.*[^.\s]$/u;
/** Names that only appear in a message as an attribution. Words with another meaning are left out. */
const ASSISTANTS = /\b(?:claude|anthropic|chatgpt|openai|codex|copilot|gemini)\b/iu;
const ATTRIBUTION = /^(?:co-authored-by|[a-z]+-session|generated-by|assisted-by):/imu;

/** The message that `git revert` writes. It cannot be amended later, so it is accepted. */
const REVERT = /^Revert ".+"$/u;
/** Git puts the diff below this line in verbose mode. */
const SCISSORS = /^# -+ >8 -+$[^]*/mu;

/** Returns what is wrong with a commit message, or an empty list. */
export function checkMessage(message: string): string[] {
  const text = message.trim();
  if (REVERT.test(text.split("\n", 1)[0] ?? "")) return [];
  const problems: string[] = [];
  if (text.includes("\n")) problems.push("the message must have one line");
  if (!FORMAT.test(text.split("\n", 1)[0] ?? ""))
    problems.push("the message must look like `feat(scope): text`");
  if (ASSISTANTS.test(text)) problems.push("the message names an assistant");
  if (ATTRIBUTION.test(text)) problems.push("the message has an attribution line");
  return problems;
}

function git(...args: string[]): string {
  return execFileSync("git", args, { encoding: "utf8" }).trim();
}

/** The commits to check: a pull request gives both ends, and a local branch starts at `origin/dev`. */
function commitRange(): string {
  const head = process.env["PR_HEAD_SHA"] ?? "HEAD";
  const base = process.env["PR_BASE_SHA"] ?? "origin/dev";
  return `${git("merge-base", base, head)}..${head}`;
}

function checkBranch(): number {
  const commits = git("rev-list", "--no-merges", commitRange()).split("\n").filter(Boolean);
  let failures = 0;
  for (const commit of commits) {
    for (const problem of checkMessage(git("log", "-1", "--format=%B", commit))) {
      console.error(`${commit.slice(0, 7)} ${problem}`);
      failures += 1;
    }
  }
  if (failures === 0) console.log(`Commit messages: ${String(commits.length)} checked, no problem`);
  return failures;
}

if (import.meta.main) {
  const messageFile = process.argv[2];
  if (messageFile === undefined) {
    if (checkBranch() > 0) process.exitCode = 1;
  } else {
    const message = readFileSync(messageFile, "utf8").replace(SCISSORS, "").replace(/^#.*$/gmu, "");
    const problems = checkMessage(message);
    for (const problem of problems) console.error(problem);
    if (problems.length > 0) process.exitCode = 1;
  }
}
