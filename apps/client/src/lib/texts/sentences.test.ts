import { expect, test } from "vitest";
import contract from "$lib/backend/contract.json" with { type: "json" };
import { ANSWERS } from "$lib/backend/answers";
import { now, usual } from "$lib/backend/fixtures/groups";
import { Words } from "./index.svelte";
import {
  faultSentence,
  reasonSentence,
  situationSentence,
  troubleSentence,
  waitSentences,
} from "./sentences";

/** A value that did not get into the text. */
const HOLE = /undefined|null|NaN|\[object/u;

test("every fault and every state of the core has a sentence in both languages", () => {
  const overview = ANSWERS.overview(contract.overview[0], "overview");
  const faults = contract.fault.map((example) => ANSWERS.fault(example, "fault"));
  const said = new Words();
  for (const language of ["en", "es"] as const) {
    said.language = language;
    const sentences = [
      ...faults.flatMap((fault) => [faultSentence(fault, said), troubleSentence(fault, said)]),
      ...overview.studies.map((study) => situationSentence(study, said, study.deadline - 5000)),
      ...overview.studies.flatMap((study) => reasonSentence(study, said) ?? []),
      ...overview.studies.flatMap((study) => waitSentences(study, said, study.deadline - 5000)),
    ];
    expect(sentences.length).toBeGreaterThan(faults.length + overview.studies.length);
    for (const sentence of sentences) {
      expect(sentence).toMatch(/^[\p{Lu}\d]/u);
      expect(sentence).not.toMatch(HOLE);
    }
  }
});

test("a person who waits knows what happens next", () => {
  const texts = new Words();
  texts.language = "en";
  const [, running, approved] = usual.studies;
  if (!running || !approved) throw new Error("the example is empty");

  const [start] = waitSentences(approved, texts, now);
  expect(start).toContain("20 or more");
  const [all] = waitSentences({ ...approved, required: approved.invited }, texts, now);
  expect(all).toContain("If one is missing");
  expect(waitSentences(approved, texts, approved.deadline)).toEqual([texts.t.wait.late]);

  expect(waitSentences(running, texts, now).join(" ")).toContain("in 11 hours");
  // An old answer of the server does not promise time that is gone.
  const late = waitSentences(running, texts, now + 24 * 60 * 60).join(" ");
  expect(late).not.toContain("come back");
  expect(late).toContain(texts.t.wait.background);
});
