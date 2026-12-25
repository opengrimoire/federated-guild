import type { Situation } from "$lib/backend";

/** Parts of the list of studies, in their order. */
export const PARTS = ["decide", "current", "ended"] as const;
export type Part = (typeof PARTS)[number];

/** The part of the list in which a study stands. */
export function partOf({ state }: Situation): Part {
  switch (state) {
    case "proposed":
      return "decide";
    case "open":
    case "approved":
    case "running":
      return "current";
    default:
      return "ended";
  }
}
