import { readFileSync } from "node:fs";
import { execFileSync } from "node:child_process";
import { parse } from "svelte/compiler";

/** One broken rule, with its place. */
export interface Problem {
  file: string;
  line: number;
  message: string;
}

/** The only files that may hold color values. */
const COLOR_FILES = new Set(["apps/client/src/lib/styles/tokens.css"]);

/** Development pages are not part of a release, so their texts are not translated. */
const DEVELOPMENT_PAGES = "apps/client/src/dev/";

/** Attributes that a person can read or hear. */
const TEXT_ATTRIBUTES = new Set([
  "alt",
  "aria-description",
  "aria-label",
  "aria-placeholder",
  "aria-roledescription",
  "aria-valuetext",
  "label",
  "placeholder",
  "title",
]);

const COLOR =
  /#(?:[0-9a-f]{8}|[0-9a-f]{6}|[0-9a-f]{3,4})\b|\b(?:rgba?|hsla?|hwb|lab|lch|oklch|oklab|color)\(/giu;
/** Color names in a declaration. The list has the names that people really type. */
const NAMED_COLOR =
  /(?:color|background|border[a-z-]*|fill|stroke|outline|shadow)\s*:[^;{}"]*(?<![\w-])(?:black|white|red|green|blue|yellow|orange|purple|pink|gr[ae]y|silver|gold|navy|teal)(?![\w-])/giu;
const NATIVE_DIALOG =
  /\b(?:window|globalThis)\s*\.\s*(?:confirm|alert|prompt)\b|(?<![.\w])(?:confirm|alert|prompt)\(/gu;
/** Domain logic lives in crates that work without the app. */
const CRATE_MANIFEST = /^crates\/[^/]+\/Cargo\.toml$/u;
const TAURI_DEPENDENCY = /^(?:tauri|federated-guild)\b.*$/gmu;
const LETTER = /\p{L}/u;

/** The catalogs with the texts of the interface. */
const CATALOGS = /^apps\/client\/src\/lib\/texts\/(?:[a-z]+\/)?[a-z]{2}\.ts$/u;
/** Words that promise more than the project can prove, in both languages. "Security" alone promises nothing. */
const PROMISE_WORD =
  /(?<!\p{L})(?:anonym\p{L}*|guarant\p{L}*|audited|secure(?:d|ly)?|safe(?:ly)?|anónim\p{L}*|garant[ií]\p{L}*|auditad\p{L}*|segur[oa]s?)(?!\p{L})/giu;

/** The document whose promises need a test. */
const PROMISES = "docs/privacy.md";
/** First cells of the tables with tests. */
const HEADERS: ReadonlySet<string> = new Set(["Promise", "Fact"]);

/** Returns the 1-based line of a character position. */
function lineAt(source: string, position: number): number {
  return source.slice(0, position).split("\n").length;
}

function matches(file: string, source: string, pattern: RegExp, message: string): Problem[] {
  return [...source.matchAll(pattern)].map((match) => ({
    file,
    line: lineAt(source, match.index),
    message: `${message}: ${match[0]}`,
  }));
}

/** Any node of the Svelte syntax tree. Only the fields that the checks read are described. */
interface SyntaxNode {
  type: string;
  start: number;
  name?: string;
  data?: string;
  value?: unknown;
  operator?: string;
}

function isSyntaxNode(value: unknown): value is SyntaxNode {
  return (
    typeof value === "object" &&
    value !== null &&
    "type" in value &&
    typeof value.type === "string" &&
    "start" in value &&
    typeof value.start === "number"
  );
}

function visit(value: unknown, onNode: (node: SyntaxNode) => boolean): void {
  if (Array.isArray(value)) {
    for (const item of value) visit(item, onNode);
    return;
  }
  if (typeof value !== "object" || value === null) return;
  if (isSyntaxNode(value) && !onNode(value)) return;
  for (const child of Object.values(value)) visit(child, onNode);
}

/** Child fields of an expression that can be shown. A call or a comparison is not shown text. */
const SHOWN_PARTS: Record<string, readonly string[]> = {
  ConditionalExpression: ["consequent", "alternate"],
  LogicalExpression: ["left", "right"],
  BinaryExpression: ["left", "right"],
  TemplateLiteral: ["quasis", "expressions"],
  ExpressionTag: ["expression"],
  HtmlTag: ["expression"],
};

/** Tells whether a value shows letters that are written in the source. */
function showsLiteralText(value: unknown): boolean {
  if (Array.isArray(value)) return value.some(showsLiteralText);
  if (!isSyntaxNode(value)) return false;
  if (value.type === "Text") return LETTER.test(value.data ?? "");
  if (value.type === "Literal") return typeof value.value === "string" && LETTER.test(value.value);
  if (value.type === "TemplateElement") return LETTER.test(JSON.stringify(value.value));
  if (value.type === "BinaryExpression" && value.operator !== "+") return false;
  const fields = new Map<string, unknown>(Object.entries(value));
  return (SHOWN_PARTS[value.type] ?? []).some((part) => showsLiteralText(fields.get(part)));
}

/** Finds native selects and texts that are not in the catalogs. */
export function checkTemplate(file: string, source: string): Problem[] {
  const problems: Problem[] = [];
  const add = (node: SyntaxNode, message: string): void => {
    problems.push({ file, line: lineAt(source, node.start), message });
  };
  visit(parse(source, { modern: true }).fragment, (node) => {
    // A style has units and names, never a text.
    if (node.type === "StyleDirective") return false;
    if (node.type === "RegularElement" && node.name === "select") add(node, "native select");
    if (["Text", "ExpressionTag", "HtmlTag"].includes(node.type) && showsLiteralText(node)) {
      add(node, "text outside the catalogs");
    }
    if (node.type !== "Attribute") return true;
    if (TEXT_ATTRIBUTES.has(node.name ?? "") && showsLiteralText(node.value)) {
      add(node, `text outside the catalogs in "${node.name ?? ""}"`);
    }
    return false;
  });
  return problems;
}

/** Applies every rule that fits a file. */
export function checkFile(file: string, source: string): Problem[] {
  const problems: Problem[] = [];
  if (!COLOR_FILES.has(file)) {
    problems.push(...matches(file, source, COLOR, "color outside the token file"));
    if (!/\.(?:ts|rs)$/u.test(file)) {
      problems.push(...matches(file, source, NAMED_COLOR, "color outside the token file"));
    }
  }
  if (/\.(?:svelte|ts)$/u.test(file)) problems.push(...matches(file, source, NATIVE_DIALOG, "native dialog"));
  if (CATALOGS.test(file)) problems.push(...matches(file, source, PROMISE_WORD, "promise without a proof"));
  if (CRATE_MANIFEST.test(file)) {
    problems.push(...matches(file, source, TAURI_DEPENDENCY, "a crate that depends on Tauri"));
  }
  if (file.endsWith(".svelte") && !file.startsWith(DEVELOPMENT_PAGES)) {
    problems.push(...checkTemplate(file, source));
  }
  return problems;
}

/** Finds a promise without a test, and a test in the table of promises that no crate has. */
export function checkPromises(file: string, source: string, sources: readonly string[]): Problem[] {
  const start = source.indexOf("\n## Promises\n");
  if (start < 0) return [{ file, line: 1, message: "no section with the promises" }];
  const problems: Problem[] = [];
  let position = start;
  for (const row of source.slice(start).split("\n")) {
    const line = lineAt(source, position);
    position += row.length + 1;
    const cells = row.split("|").slice(1, -1);
    if (cells.length < 2 || /^[\s-]*$/u.test(cells[0] ?? "") || HEADERS.has(cells[0]?.trim() ?? "")) continue;
    const tests = [...(cells.at(-1) ?? "").matchAll(/`(\w+)`/gu)].map((match) => match[1] ?? "");
    if (tests.length === 0) problems.push({ file, line, message: "a promise without a test" });
    for (const test of tests) {
      const definition = new RegExp(`\\bfn ${test}\\(`, "u");
      if (!sources.some((code) => definition.test(code))) {
        problems.push({ file, line, message: `a promise with a test that does not exist: ${test}` });
      }
    }
  }
  return problems;
}

/** The files of some folders that Git knows or would add. */
function repositoryFiles(folders: readonly string[]): string[] {
  const output = execFileSync("git", ["ls-files", "--cached", "--others", "--exclude-standard", ...folders], {
    encoding: "utf8",
  });
  return output.split("\n").filter((file) => file !== "");
}

/** Tells whether the rules for colors, texts and dependencies apply to a file. */
function hasRules(file: string): boolean {
  return (
    (/\.(?:svelte|ts|css|rs)$/u.test(file) || CRATE_MANIFEST.test(file)) &&
    !/(?:^|\/)(?:fixtures|tests?)\//u.test(file)
  );
}

if (import.meta.main) {
  const read = (file: string): string => readFileSync(file, "utf8");
  const files = repositoryFiles(["apps/client/src", "crates"]);
  // The new interface has its own rules in `tools/xtask`. Here it only has tests of promises.
  const tested = [...files, ...repositoryFiles(["apps/desktop/src"])];
  const crates = tested.filter((file) => file.endsWith(".rs")).map(read);
  const problems = [
    ...files.filter(hasRules).flatMap((file) => checkFile(file, read(file))),
    ...checkPromises(PROMISES, read(PROMISES), crates),
  ];
  for (const { file, line, message } of problems) console.error(`${file}:${String(line)} ${message}`);
  if (problems.length > 0) process.exitCode = 1;
  else console.log("Repository rules: no problem");
}
