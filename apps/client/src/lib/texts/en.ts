import type { Combine, RowUnit } from "$lib/backend/study";
import type { Template } from "$lib/backend/draft";
import type { Failure, ReadError, SimpleFault, Stop } from "$lib/backend/types";
import type { PeriodUnit } from "$lib/format/period";
import { file } from "./file/en";
import { history } from "./history/en";
import { result } from "./result/en";
import { study } from "./study/en";

/** A reason why a file cannot be read that needs no other value. */
type SimpleReadError = Exclude<ReadError["kind"], "unsupported" | "open_quote">;
type OtherFormat = Extract<ReadError, { kind: "unsupported" }>["format"];

/** Texts that a new study starts with. */
export interface StudyTexts {
  readonly title: string;
  readonly purpose: string;
  readonly label: string;
  readonly meaning: string;
  readonly unit: string;
  /** The first list of categories. */
  readonly category: string;
}

interface TemplateTexts {
  readonly name: string;
  /** Without it, the person writes every text. */
  readonly start?: StudyTexts;
}

/** English texts of the interface. */
export const en = {
  name: "Federated Guild",
  tryAgain: "Try again",
  back: "Back",
  done: "Done",
  loading: "Loading",
  areas: {
    label: "Areas",
    menu: "Menu",
    menuWith: (undecided: string): string => `Menu, ${undecided}`,
    studies: "Studies",
    groups: "Groups",
    history: "History",
    settings: "Settings",
    undecided: (count: string): string => `${count} to decide`,
  },
  desk: {
    loading: "Opening your groups and studies",
    slow: "If the system asks for the password of the keyring, write it there.",
    answered: (moment: string): string => `Last answer: ${moment}`,
    of: (group: string, problem: string): string => `${group}: ${problem}`,
  },
  studies: {
    none: "There are no studies yet. When the administrator of your group proposes one, it appears here.",
    noneProposed: "There are no studies yet. You can propose one to your group.",
    decide: "Your decision",
    current: "In progress",
    ended: "Ended",
    proposed: (moment: string): string => `Decide by ${moment}`,
    proposedIn: (moment: string, distance: string): string => `Decide by ${moment} (${distance})`,
    missed: (day: string): string => `The time to decide ended on ${day}`,
    declined: "You do not take part",
    open: (ready: string, invited: string): string => `${ready} of ${invited} organizations are ready`,
    openUnknown: "Waits for the organizations",
    approved: (ready: string, invited: string): string =>
      `You approved. ${ready} of ${invited} organizations are ready`,
    approvedUnknown: "You approved",
    left_out: "The study started without your organization",
    elsewhere:
      "Your organization took part from another computer, or before this one came back from a copy. This computer has no record of it",
    running: "The computers are working on it. Keep the app open",
    stopped: "Your organization stopped",
    done: (count: string): string => `Result with ${count} organizations`,
    doneUnknown: "The result is here",
    finished: "The organizations have the result",
    failed: "There is no result",
    expired: "The result is not available any more. Your computer was off for too long",
  },
  /** What happens next, while a person can only wait. */
  wait: {
    start: (moment: string, required: string): string =>
      `It starts when all are ready. If not, it starts on ${moment} with the ones that are ready, if they are ${required} or more.`,
    startAll: (moment: string): string =>
      `It starts when all are ready. If one is missing on ${moment}, there is no result.`,
    all: "All are ready, so it starts by itself as soon as the computer of the administrator is on.",
    late: "The time to approve has ended. The study starts when the computer of the administrator is on.",
    counts: "The computers are counting how many organizations have data in each part.",
    values: "The computers are adding the protected numbers.",
    again: "The first time did not work, so they do it again.",
    end: (moment: string, distance: string): string =>
      `Computers that are off have until ${moment} to come back (${distance}).`,
    usual: "If all the computers are on, it usually ends in a few minutes.",
    background: "You can make the window small and use the computer for other things.",
  },
  stops: {
    person: "You stopped it.",
    few_members_differ:
      "The group is almost the same as in an earlier study. The difference between both results could show the numbers of a few organizations.",
    combination: "Together with earlier results, this one could show the numbers of a few organizations.",
    other_division:
      "An earlier study divides the same data in another way, such as other categories, periods or minimums. Both together could show a part that was hidden.",
    other_numbers: "An earlier study used another column, another unit or other limits for the same data.",
    missing_record:
      "Your organization took part in a study about the same months, and this computer has no record of it. So it cannot check if both results together show your numbers.",
    contradiction: "The numbers of the group contradict each other, so your computer did not continue.",
  } satisfies Record<Stop, string>,
  failures: {
    withdrawn: "The administrator withdrew it.",
    not_started: "The administrator did not start it in time.",
    too_few_approvals: "Too few organizations approved it.",
    too_few_members: "Too many computers were off.",
    refused:
      "Too many organizations stopped, for example because an earlier study asked for the same data. Another study can ask for other months or other numbers.",
    nothing_visible: "No part of the result has enough organizations.",
    damaged: "An organization sent something that damaged the total.",
  } satisfies Record<Failure, string>,
  faults: {
    broken: "The app has a fault. Close it and open it again.",
    already_open: "The app is already open, or another program uses its folder. Close it and try again.",
    folder: "The app cannot use its folder. Look if the disk is full and if your account can write there.",
    keyring:
      "The app keeps the key of your data in the keyring of the system, and the keyring did not answer. Unlock it and try again.",
    key_missing:
      "Your data is on this computer, but its key is not in the keyring of the system. The app changed nothing. If you have a copy, you can go on from it.",
    wrong_key:
      "The key does not open the data on this computer. The app changed nothing. If you have a copy, you can go on from it.",
    storage: "The app could not read or write its data on this computer.",
    damaged_data:
      "The data of the app on this computer is damaged. If you have a copy, you can go on from it.",
    other_version: "A newer version of the app wrote the data on this computer. Install that version again.",
    not_a_copy: "This file is not a copy of Federated Guild, or it is damaged.",
    wrong_copy_key: "This key does not open the copy. Look if it is complete and if it belongs to this file.",
    has_groups: "This computer already has a group, so it cannot go on from a copy.",
    file_access:
      "The app could not read or write this file. Look if the file is still there, if the disk is full and if another program uses it.",
    unknown_analysis: "This version of the app cannot do this kind of study.",
    unreachable: "The server does not answer. Look at your internet connection and try again.",
    untrusted:
      "The app cannot confirm that this is the right server. Do not continue, and tell the administrator.",
    setup: "The app could not prepare its connections. If it uses its own certificate, look at that file.",
    bad_answer: "The server sent something that does not fit. The app did not use it.",
    refused: "The server does not accept your organization in this group. Ask the administrator.",
    unknown_to_server: "The server does not know this group or study any more. Ask the administrator.",
    unknown_invitation: "The server does not know this invitation. Ask for a new one.",
    changed: "Something changed in the meantime. Look at it again.",
    busy: "The server has too much work now. Try again in a minute.",
    server_full: "The server has no place for more. Tell the person who operates it.",
    server_fault: "The server has a fault. Tell the person who operates it.",
    damaged_invitation: "The invitation is not complete. Copy the whole text again.",
    bad_address: "This is not the address of a server. An example is https://guild.example.",
    bad_name: "Write a name of at most 120 characters.",
    too_recent:
      "Prices, sales and costs need to be at least 3 months old, because recent numbers between competitors can break the law.",
    future: "The study has a period that has not ended.",
    unfit_study: "The study is not complete or is too large.",
    unfit_data: "The numbers of the file do not fit the study.",
    unknown: "This group or study is not on this computer any more.",
    not_administrator: "Only the administrator of the group can do this.",
    full_group: "The group has no place for another organization.",
  } satisfies Record<SimpleFault, string>,
  files: {
    too_large:
      "The file is too large. Save only the months of the study in another file and choose that one.",
    not_a_table: "The app found no table in this file.",
    locked: "The file has a password. Save it without one and choose it again.",
    damaged: "The app cannot read this file. Open it in Excel, save it again and choose the new one.",
    wrong_encoding: "The letters of this file do not fit this choice. Choose another one.",
    empty: "The file is empty.",
  } satisfies Record<SimpleReadError, string>,
  otherFormats: {
    binary_excel:
      "The app does not read this older format of Excel. Save the file as .xlsx and choose that one.",
    open_document: "The app does not read this format. Save the file as .xlsx or CSV and choose that one.",
    web_page:
      "This file is a web page, also when its name says Excel. Open it in Excel, save it as .xlsx and choose that one.",
    pdf: "This file is a PDF. The app needs the same table as Excel or CSV.",
  } satisfies Record<OtherFormat, string>,
  openQuote: (line: string): string =>
    `A quotation mark in line ${line} has no end. Correct it in the file and choose it again.`,
  /** Problems that end without the person, while the app keeps trying. */
  passing: {
    unreachable: "The server does not answer. The app keeps trying.",
    busy: "The server has too much work now. The app keeps trying.",
  } satisfies Partial<Record<SimpleFault, string>>,
  tooFew: (found: string, required: string): string =>
    `${found} organizations are ready, and the study needs ${required}.`,
  otherFault: "The app has a fault. Close it and open it again.",
  groups: {
    administers: "You administer this group.",
    waiting:
      "You joined. The administrator's computer adds your organization the next time that its app is open.",
    organizations: "Organizations",
    invitations: "Invitations",
    server: "Server",
  },
  join: {
    title: "Join a group",
    invitation: "Invitation",
    note: "Paste the whole text that the administrator sent you.",
    group: "Group",
    organization: "Your organization",
    why: "Compare your numbers with other organizations. Your file stays on this computer, and only protected numbers leave it.",
    join: "Join",
    already: "This computer is already in this group.",
  },
  create: {
    title: "Create a group",
    who: "For the person who invites the organizations and proposes the studies.",
    name: "Name of the group",
    organization: "Your organization",
    organizationNote: "Leave it empty if you only administer the group and bring no data.",
    server: "Address of the server",
    serverNote: "The person who operates the server gives it to you.",
    code: "Code",
    codeNote: "Only if the server asks for one.",
    create: "Create",
  },
  quarter: (quarter: string, year: string): string => `Q${quarter} ${year}`,
  templates: {
    income: {
      name: "Income of each day",
      start: {
        title: "How much do we sell on a normal day?",
        purpose: "To know if a month was good or bad for everybody, or only for one organization.",
        label: "Income of the day",
        meaning: "Everything sold in one day, with taxes and without cancelled sales.",
        unit: "USD",
        category: "Sector",
      },
    },
    spend: {
      name: "Average spend",
      start: {
        title: "How much does a customer spend?",
        purpose: "To know if customers spend more or less than in similar places.",
        label: "Spend of a customer",
        meaning: "The total of one sale, with taxes and without cancelled sales.",
        unit: "USD",
        category: "Department",
      },
    },
    occupancy: {
      name: "Occupancy",
      start: {
        title: "How full are we?",
        purpose: "To know if a month was slow for everybody, or only for one organization.",
        label: "Occupancy",
        meaning: "Rooms used in one day, for each 100 that could be used.",
        unit: "%",
        category: "Type of room",
      },
    },
    days: {
      name: "Days until an answer",
      start: {
        title: "How long do people wait for an answer?",
        purpose: "To know which requests take longer here than in similar offices.",
        label: "Days until the answer",
        meaning: "Days from the request until its answer, with weekends.",
        unit: "days",
        category: "Type of request",
      },
    },
    own: { name: "Another number" },
  } satisfies Record<Template, TemplateTexts> as Record<Template, TemplateTexts>,
  propose: {
    title: "Propose a study",
    question: "Question",
    purpose: "What the answer is for",
    numbers: "Number to compare",
    label: "Name",
    meaning: "What it means exactly",
    meaningNote: "Everybody connects a column with this meaning, so say what counts and what does not.",
    unit: "Unit",
    decimals: "Decimals",
    min: "Lowest accepted",
    max: "Highest accepted",
    boundsNote: "Numbers outside these limits are left out, after the organization confirms it.",
    commercial: "Is it a price, a sale or a cost?",
    yes: "Yes",
    no: "No",
    commercialNote:
      "Then the study only has numbers from at least 3 months ago, because recent ones between competitors can break the law.",
    row: "One number for each",
    rows: { record: "Row of the file", day: "Day", week: "Week", month: "Month" } satisfies Record<
      RowUnit,
      string
    >,
    combine: {
      day: "Several rows of the same day",
      week: "Several rows of the same week",
      month: "Several rows of the same month",
    } satisfies Record<Exclude<RowUnit, "record">, string>,
    combines: { sum: "Add them", mean: "Average them" } satisfies Record<Combine, string>,
    addNumber: "Add a number",
    newNumber: "Another number",
    remove: (name: string): string => `Remove ${name}`,
    categories: "Categories",
    category: "Name",
    levels: "Options",
    levelsNote: "One in each line. Each organization says which of its words belong to each option.",
    addCategory: "Add a category",
    time: "Months",
    unitOfTime: "Compare each",
    units: { month: "Month", quarter: "Quarter", year: "Year" } satisfies Record<PeriodUnit, string>,
    first: "From",
    last: "Until",
    participation: "Participation",
    group: "Organizations that it needs to start",
    groupNote: (members: string): string => `The group has ${members}.`,
    decision: "Days to decide",
    exchange: "Hours that a computer can be off",
    exchangeNote: "After this time the study goes on without that organization.",
    propose: "Propose to the group",
    flaws: {
      empty: "Write something here.",
      text: "This text is too long, or has letters that nobody can see.",
      duplicate: "Another one has the same name.",
      order: "The end is before the start.",
      bounds: "The highest number needs to be larger than the lowest one.",
      other: "The app cannot propose this study.",
      too_large: "The study has too many parts. Take fewer months, options or numbers.",
      number: "Write a whole number.",
      range: (min: string, max: string): string => `Write a number from ${min} to ${max}.`,
      smallGroup: (members: string, min: string): string =>
        `The group has ${members} organizations, and a study needs at least ${min}.`,
      sameCategory: (name: string): string => `“${name}” is there twice.`,
      badCategory: (name: string): string => `“${name}” is too long, or has letters that nobody can see.`,
      categories: (min: string, max: string): string => `Write from ${min} to ${max} options.`,
    },
    outcome: {
      label: "What leaves and what comes back",
      sends: "Each organization sends, protected",
      has: "If it has enough data",
      rows: {
        record: "How many rows it has",
        day: "How many days it has",
        week: "How many weeks it has",
        month: "How many months it has",
      } satisfies Record<RowUnit, string>,
      average: "Its average, and the square of that average",
      gets: "Everybody gets",
      group: "The average of the organizations",
      spread: "How different the organizations are",
      organizations: "How many organizations there are",
      each: {
        month: (count: number, parts: string): string =>
          `This for each month, option and number: ${count === 1 ? "1 part" : `${parts} parts`}.`,
        quarter: (count: number, parts: string): string =>
          `This for each quarter, option and number: ${count === 1 ? "1 part" : `${parts} parts`}.`,
        year: (count: number, parts: string): string =>
          `This for each year, option and number: ${count === 1 ? "1 part" : `${parts} parts`}.`,
      } satisfies Record<PeriodUnit, unknown>,
      hidden: (min: string): string => `A part with fewer than ${min} organizations stays hidden.`,
      small: (group: string): string =>
        `With ${group} organizations, many parts of the result can stay hidden. A larger group shows more of them.`,
    },
  },
  invite: {
    organization: "Name of the organization",
    invite: "Invite",
    waiting: "Not in the group yet",
    show: "Show",
    title: (organization: string): string => `Invitation for ${organization}`,
    note: (organization: string): string =>
      `Send this text only to ${organization}, which pastes it in its own app. Whoever has it can join with this name.`,
  },
  copies: {
    title: "Copy",
    never:
      "Your place in the group and your results are only on this computer. With a copy you can go on from another one.",
    old: (studies: number, count: string, day: string): string =>
      studies === 1
        ? `Your last copy is of ${day}. It does not have your last study.`
        : `Your last copy is of ${day}. It does not have your last ${count} studies.`,
    last: (day: string): string => `Last copy: ${day}`,
    make: "Make a copy",
    fileName: (day: string): string => `Federated Guild ${day}.guildcopy`,
    keyTitle: "Key of the copy",
    keyNote:
      "Nobody can open the copy without this key, and the app does not show it again. Keep it apart from the file.",
    notCopied: "You did not copy the key. Without it, nobody can open this copy.",
    keep: "I have the key",
    back: "Go on from a copy",
    use: "Choose the file of the copy",
    key: "Key of the copy",
    restore: "Go on from this copy",
  },
  copyField: {
    copy: "Copy",
    copied: "Copied",
    selected: "The app could not copy it. The text is selected, so press Ctrl and C.",
  },
  closing: {
    title: "A study needs this computer",
    why: "Your organization is in a study that has not ended. If the app is closed, your computer does not answer, and your numbers can stay out of the result.",
    close: "Close",
    keep: "Keep it open in the background",
  },
  settings: {
    theme: "Theme",
    themes: { system: "As the system", light: "Light", dark: "Dark" },
    language: "Language",
    languages: { en: "English", es: "Español" },
    data: "Data",
    key: "Key of the data",
    keys: { keyring: "In the keyring of the system", file: "In a file of the same folder" },
    version: "Version",
    license: "License",
    apache: "Apache 2.0",
    licenses: "Licenses of its parts",
    noLicenses: "The app could not read the licenses.",
    troubles: {
      read: "The app could not read your choices, so it follows the system.",
      save: "The app could not save this choice. It works until you close the app.",
    },
  },
  save: { table: "Save as CSV", saved: "Saved." },
  file,
  history,
  result,
  study,
};

/** The texts that each language has. */
export type Texts = typeof en;
