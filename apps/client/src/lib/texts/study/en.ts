import type { Exposure, NumbersWords, RowUnit } from "$lib/backend/study";
import type { PeriodUnit } from "$lib/format/period";

/** English texts of the page of one study. */
export const study = {
  asked: "What is asked",
  rows: {
    record: "Each row counts",
    day: "One number for each day",
    week: "One number for each week",
    month: "One number for each month",
  } satisfies Record<RowUnit, string>,
  accepted: (low: string, high: string): string => `Accepts from ${low} to ${high}`,
  time: "Time",
  times: {
    month: (first: string, last: string): string => `Each month from ${first} to ${last}`,
    quarter: (first: string, last: string): string => `Each quarter from ${first} to ${last}`,
    year: (first: string, last: string): string => `Each year from ${first} to ${last}`,
  } satisfies Record<PeriodUnit, unknown>,
  hidden: "Hidden parts",
  enough: {
    record: (organizations: string, rows: string): string =>
      `The ones with fewer than ${organizations} organizations that have ${rows} rows or more`,
    day: (organizations: string, rows: string): string =>
      `The ones with fewer than ${organizations} organizations that have ${rows} days or more`,
    week: (organizations: string, rows: string): string =>
      `The ones with fewer than ${organizations} organizations that have ${rows} weeks or more`,
    month: (organizations: string, rows: string): string =>
      `The ones with fewer than ${organizations} organizations that have ${rows} months or more`,
  } satisfies Record<RowUnit, unknown>,
  people: "Who takes part",
  group: "Group",
  server: "Server",
  invited: (count: string): string => `${count} asked`,
  participants: (count: string): string => `${count} take part`,
  unknownPeople: "The names are not here yet.",
  stays: "Stays on this computer",
  file: "File",
  noFile: "To decide, connect the file that has these numbers. You see what would leave before you approve.",
  change: "Look at the connection",
  leaves: "Leaves this computer",
  most: "At most these numbers, and protected. A part leaves only when enough organizations have data in it.",
  otherParts: (count: number, text: string): string =>
    count === 1
      ? "For 1 other part, only that you have no data."
      : `For ${text} other parts, only that you have no data.`,
  noParts: "Only that you have no data in any part. The study would get no number of yours.",
  noData: "No data",
  onlyCounted: "Only that you have enough data",
  moreParts: "Show more parts",
  units: { record: "Rows", day: "Days", week: "Weeks", month: "Months" } satisfies Record<RowUnit, string>,
  columns: {
    study: "Study",
    title: "Title",
    group: "Group",
    server: "Server",
    first_sent: "First number left",
    last_sent: "Last number left",
    period: "Time",
    measure: "Number",
    unit: "Unit",
    counted: "Counted",
    has_data: "Has data",
    rows: "Rows",
    sum: "Sum",
    squares: "Sum of the squares",
    average: "Average",
    average_square: "Square of the average",
  } satisfies NumbersWords,
  sees: "Who sees what",
  seers: {
    server: "Server",
    serverSees:
      "Who takes part, when and from which network address, this study, and the totals and counts of the group. Not your numbers.",
    members: "Organizations",
    membersSee:
      "Who takes part, and the result: the averages, how different the organizations are, and how many there are. Not your numbers.",
    administrator: "Administrator",
    administratorSees: "The same as the organizations, and who approved.",
  },
  exposed: "What the others can still find out",
  unitWords: {
    record: "rows",
    day: "days",
    week: "weeks",
    month: "months",
  } satisfies Record<RowUnit, string>,
  exposure: {
    others_together: () => "If all the other organizations join their numbers, they can calculate yours.",
    member_list: () =>
      "Invented organizations could leave yours alone in the group. Look if you know the names above.",
    counts: () =>
      "The group sees how many organizations have data in each part. Together with what they know, this can show if yours has data there.",
    rows: (unit) => `The group sees how many ${unit} each visible part has in total.`,
    large_member: (unit) =>
      `If most of the ${unit} of a part are yours, its average of all ${unit} describes mostly your organization.`,
    participation: () => "The server and the group know that you take part.",
    helpers: () =>
      "Organizations that help the server can lower your protection. It needs that they are fewer than one third of the group.",
  } satisfies Record<Exposure, (unit: string) => string>,
  approve: "Approve and take part",
  decline: "Do not take part",
  definition: "The exact text that you approve",
  identifier: "Identifier",
  stop: "Stop taking part",
  stopTitle: "Stop taking part?",
  stopNote: "Your organization leaves this study and does not get its result. It cannot come back to it.",
  start: "Start now",
  startTitle: "Start with the organizations that are ready?",
  startNote: (ready: string, invited: string): string =>
    `${ready} of ${invited} organizations are ready. The others stay out of this study.`,
  withdraw: "Withdraw the study",
  withdrawTitle: "Withdraw the study?",
  withdrawNote: "It ends for the whole group. You can propose it again.",
  cancel: "Go back",
};

export type StudyPageTexts = typeof study;
