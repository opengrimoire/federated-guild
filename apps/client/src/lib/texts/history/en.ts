/** English texts of the record of what left this computer. */
export const history = {
  none: "No number has left this computer.",
  left: (moment: string): string => `Left on ${moment}`,
  leftTitle: "What left this computer",
  look: "Look at the record",
  study: "Look at the study",
  purpose: "Purpose",
  approved: "Approved",
  counts: "If there is enough data in each part",
  values: "Your numbers in the parts with enough organizations",
  again: (what: string): string => `${what}, for the second time`,
  numbers: (count: number, text: string): string => (count === 1 ? "1 number" : `${text} numbers`),
  protected:
    "These are your numbers before their protection. Each one left hidden with random numbers, so the server can only read the total of the group. The quantities are larger than the tables, because parts without your data leave as zeros, and one more number for each part says if you have data in it.",
  noParts: "Only that you have no data in any part.",
  fileName: (title: string): string => `What left, ${title}`,
};

export type HistoryTexts = typeof history;
