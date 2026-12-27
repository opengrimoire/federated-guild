import { describe, expect, it } from "vitest";
import { checkMessage } from "./commit-messages.ts";
import { isAllowed, pythonLicense } from "./licenses.ts";
import { checkFile, checkPromises } from "./repository-rules.ts";

const messages = (file: string, source: string): string[] =>
  checkFile(file, source).map(({ message }) => message);

describe("repository rules", () => {
  it("finds a color outside the token file", () => {
    expect(messages("apps/client/src/a.css", "a { color: #0F5E6B }")).toHaveLength(1);
    expect(messages("apps/client/src/a.css", "a { color: rgb(1 2 3) }")).toHaveLength(1);
    expect(messages("apps/client/src/lib/styles/tokens.css", "a { color: #0F5E6B }")).toEqual([]);
    expect(messages("apps/client/src/a.css", "#app { color: var(--color-text) }")).toEqual([]);
    expect(messages("apps/client/src/a.css", "a { border: 1px solid red }")).toHaveLength(1);
    expect(
      messages("apps/client/src/a.css", "a { white-space: nowrap; color: var(--color-red) }"),
    ).toHaveLength(0);
  });

  it("finds native controls", () => {
    expect(messages("apps/client/src/A.svelte", "<select></select>")).toEqual(["native select"]);
    expect(messages("apps/client/src/a.ts", "if (window.confirm(text)) go();")).toHaveLength(1);
    expect(messages("apps/client/src/a.ts", "dialog.confirm(text)")).toEqual([]);
  });

  it("finds a text outside the catalogs", () => {
    expect(messages("apps/client/src/A.svelte", `<p>{open ? "Close" : t.open}</p>`)).toHaveLength(1);
    expect(messages("apps/client/src/A.svelte", "<p title={`Close ${a}`}></p>")).toHaveLength(1);
    expect(messages("apps/client/src/A.svelte", `<p>{format("short", a)}{a === "x" ? 1 : 2}</p>`)).toEqual(
      [],
    );
    expect(messages("apps/client/src/A.svelte", "<p>Group</p>")).toHaveLength(1);
    expect(messages("apps/client/src/A.svelte", `<p style:left="{a}px"></p>`)).toEqual([]);
    expect(messages("apps/client/src/A.svelte", '<button aria-label="Close"></button>')).toHaveLength(1);
    expect(messages("apps/client/src/A.svelte", '{#if a}<p title="No {a}">1</p>{/if}')).toHaveLength(1);
    expect(messages("apps/client/src/A.svelte", '<p class="x" title={t.close}>{t.sales}</p>')).toEqual([]);
  });
});

describe("catalogs", () => {
  it("finds a word that promises more than the project can prove", () => {
    const en = "apps/client/src/lib/texts/en.ts";
    expect(messages(en, '{ a: "Your data is anonymous", b: "A secure server" }')).toHaveLength(2);
    expect(messages("apps/client/src/lib/texts/es.ts", '{ a: "Es seguro y está garantizado" }')).toHaveLength(
      2,
    );
    expect(messages("apps/client/src/lib/texts/file/en.ts", '{ a: "A secure file" }')).toHaveLength(1);
    expect(messages(en, '{ a: "The computers calculate the total" }')).toEqual([]);
    expect(messages("apps/client/src/lib/texts/index.ts", "const secure = 1;")).toEqual([]);
  });
});

describe("crates", () => {
  it("finds a crate that depends on Tauri", () => {
    expect(messages("crates/a/Cargo.toml", "[dependencies]\ntauri.workspace = true\n")).toHaveLength(1);
    expect(messages("crates/a/Cargo.toml", "[dependencies]\nserde.workspace = true\n")).toEqual([]);
    expect(messages("apps/client/src-tauri/Cargo.toml", "tauri.workspace = true\n")).toEqual([]);
  });
});

describe("commit messages", () => {
  it("accepts one conventional line", () => {
    expect(checkMessage("feat(data): read exact decimals\n")).toEqual([]);
    expect(checkMessage("fix: keep the cursor in the table")).toEqual([]);
  });

  it("refuses other shapes and attributions", () => {
    expect(checkMessage("Added things")).toHaveLength(1);
    expect(checkMessage("feat: a thing\n\nMore text")).toHaveLength(1);
    expect(checkMessage("feat: a thing\n\nCo-authored-by: A <a@example.org>")).toHaveLength(2);
    expect(checkMessage("feat: a thing from openai")).toHaveLength(1);
  });
});

describe("licenses", () => {
  it("evaluates expressions", () => {
    expect(isAllowed("MIT OR GPL-2.0-only")).toBe(true);
    expect(isAllowed("MIT AND GPL-2.0-only")).toBe(false);
    expect(isAllowed("(MIT OR Apache-2.0) AND Unicode-3.0")).toBe(true);
    expect(isAllowed("Unlicense/MIT")).toBe(true);
    expect(isAllowed("Apache-2.0 WITH LLVM-exception OR MIT")).toBe(true);
    expect(isAllowed("")).toBe(false);
  });

  it("reads Python metadata", () => {
    expect(pythonLicense("Name: a\nLicense-Expression: MIT\n\nLicense: GPL")).toEqual({
      name: "a",
      license: "MIT",
    });
    expect(pythonLicense("Name: b\nClassifier: License :: OSI Approved :: BSD License\n").license).toBe(
      "BSD-3-Clause",
    );
  });
});

describe("promises", () => {
  const check = (row: string): string[] =>
    checkPromises("a.md", `# A\n\n## Promises\n\n| Promise | Tests |\n| --- | --- |\n${row}\n`, [
      "fn stops_it() {}",
    ]).map(({ line, message }) => `${String(line)} ${message}`);

  it("needs a test that exists for each promise", () => {
    expect(check("| It is safe | `stops_it` |")).toEqual([]);
    expect(check("| It is safe | Trust us |")).toEqual(["7 a promise without a test"]);
    expect(check("| It is safe | `stops` |")).toEqual(["7 a promise with a test that does not exist: stops"]);
    expect(checkPromises("a.md", "# A\n", [])).toHaveLength(1);
  });
});
