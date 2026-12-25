import { expect, test } from "vitest";
import contract from "$lib/backend/contract.json" with { type: "json" };
import { ANSWERS } from "$lib/backend/answers";
import { Words } from "./index.svelte";
import { faultSentence, reasonSentence, situationSentence, troubleSentence } from "./sentences";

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
    ];
    expect(sentences.length).toBeGreaterThan(faults.length + overview.studies.length);
    for (const sentence of sentences) {
      expect(sentence).toMatch(/^[\p{Lu}\d]/u);
      expect(sentence).not.toMatch(HOLE);
    }
  }
});
