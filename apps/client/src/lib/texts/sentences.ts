import type { Fault, ReadError, StudyLine } from "$lib/backend";
import type { Texts } from "./en";
import type { Words } from "./index.svelte";

/** Says what happened, what still works and what to do. `other` is a fault of the interface itself. */
export function faultSentence(fault: Fault | "other", words: Words): string {
  const { t, format } = words;
  if (fault === "other") return t.otherFault;
  switch (fault.code) {
    case "changed_sources":
    case "unsafe_group":
      return t.stops[fault.reason];
    case "too_few":
      return t.tooFew(format.count(fault.found), format.count(fault.required));
    case "file":
      return readErrorSentence(fault.reason, words);
    default:
      return t.faults[fault.code];
  }
}

function readErrorSentence(reason: ReadError, { t, format }: Words): string {
  switch (reason.kind) {
    case "unsupported":
      return t.otherFormats[reason.format];
    case "open_quote":
      return t.openQuote(format.count(reason.line));
    default:
      return t.files[reason.kind];
  }
}

/** Says a problem that the app met while it works alone, where the person did not ask for anything. */
export function troubleSentence(fault: Fault, words: Words): string {
  return isPassing(fault) ? words.t.passing[fault.code] : faultSentence(fault, words);
}

/** Tells whether the problem ends without the person. */
export function isPassing(fault: Fault): fault is Fault & { readonly code: keyof Texts["passing"] } {
  return fault.code === "unreachable" || fault.code === "busy";
}

/** Says where a study is. The reason of an end is in {@link reasonSentence}. */
export function situationSentence(study: StudyLine, { t, format }: Words, now: number): string {
  const { situation, deadline, approvals, participants } = study;
  const texts = t.studies;
  const invited = format.count(study.invited);
  switch (situation.state) {
    case "proposed": {
      const distance = format.distance(deadline, now);
      return distance === undefined
        ? texts.proposed(format.moment(deadline))
        : texts.proposedIn(format.moment(deadline), distance);
    }
    case "missed":
      return texts.missed(format.day(deadline));
    case "open":
      return approvals === null ? texts.openUnknown : texts.open(format.count(approvals), invited);
    case "approved":
      return approvals === null ? texts.approvedUnknown : texts.approved(format.count(approvals), invited);
    case "done":
      return participants === null ? texts.doneUnknown : texts.done(format.count(participants));
    default:
      return texts[situation.state];
  }
}

/** Says what happens next, while a person can only wait. */
export function waitSentences(study: StudyLine, { t, format }: Words, now: number): readonly string[] {
  const { situation, deadline, work } = study;
  const texts = t.wait;
  if (situation.state === "open" || situation.state === "approved") {
    if (now >= deadline) return [texts.late];
    if (study.approvals !== null && study.approvals >= study.invited) return [texts.all];
    const moment = format.moment(deadline);
    const needsAll = study.required >= study.invited;
    return [needsAll ? texts.startAll(moment) : texts.start(moment, format.count(study.required))];
  }
  if (situation.state !== "running") return [];
  const distance = work && work.end > now ? format.distance(work.end, now) : undefined;
  return [
    ...(work ? [texts[work.sum]] : []),
    ...(work?.attempt === "second" ? [texts.again] : []),
    ...(work && distance !== undefined ? [texts.end(format.moment(work.end), distance)] : []),
    ...(work ? [texts.usual] : []),
    ...(study.can_stop ? [texts.background] : []),
  ];
}

/** Says why a study ended without a result for this organization. */
export function reasonSentence({ situation }: StudyLine, { t }: Words): string | undefined {
  if (situation.state === "stopped") return t.stops[situation.reason];
  if (situation.state === "failed") return t.failures[situation.reason];
  return undefined;
}
