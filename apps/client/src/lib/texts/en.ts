import type { Failure, ReadError, SimpleFault, Stop } from "$lib/backend/types";

/** A reason why a file cannot be read that needs no other value. */
type SimpleReadError = Exclude<ReadError["kind"], "unsupported" | "open_quote">;
type OtherFormat = Extract<ReadError, { kind: "unsupported" }>["format"];

/** English texts of the interface. */
export const en = {
  name: "Federated Guild",
  tryAgain: "Try again",
  areas: {
    label: "Areas",
    menu: "Menu",
    menuWith: (undecided: string): string => `Menu, ${undecided}`,
    studies: "Studies",
    groups: "Groups",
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
    none: "There are no studies yet.",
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
  stops: {
    person: "You stopped it.",
    few_members_differ:
      "The group is almost the same as in an earlier study. The difference between both results could show the numbers of a few organizations.",
    combination: "Together with earlier results, this one could show the numbers of a few organizations.",
    other_division:
      "An earlier study has the same data with other categories or periods. Both together could show a part that was hidden.",
    other_numbers: "An earlier study used another column or another unit for the same data.",
    missing_record:
      "Your organization took part in a study about the same months, and this computer has no record of it. So it cannot check if both results together show your numbers.",
    contradiction: "The numbers of the group contradict each other, so your computer did not continue.",
  } satisfies Record<Stop, string>,
  failures: {
    withdrawn: "The administrator withdrew it.",
    not_started: "The administrator did not start it in time.",
    too_few_approvals: "Too few organizations approved it.",
    too_few_members: "Too many computers were off.",
    refused: "Too many organizations stopped, for example because of an earlier study.",
    nothing_visible: "No part of the result has enough organizations.",
    damaged: "An organization sent something that damaged the total.",
  } satisfies Record<Failure, string>,
  faults: {
    already_open: "The app is already open, or another program uses its folder. Close it and try again.",
    folder: "The app cannot use its folder. Look if the disk is full and if your account can write there.",
    keyring:
      "The app keeps the key of your data in the keyring of the system, and the keyring did not answer. Unlock it and try again.",
    key_missing:
      "Your data is on this computer, but its key is not in the keyring of the system. The app changed nothing. If you have a copy, you can go on from it.",
    wrong_key:
      "The key does not open the data on this computer. The app changed nothing. If you have a copy, you can go on from it.",
    storage: "The app could not read or write its data on this computer.",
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
    none: "This computer is in no group yet.",
    administers: "You administer it",
    waiting: "The administrator has not added your organization yet",
    organizations: "Organizations",
    invited: "Invited",
    server: "Server",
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
    troubles: {
      read: "The app could not read your choices, so it follows the system.",
      save: "The app could not save this choice. It works until you close the app.",
    },
  },
};

/** The texts that each language has. */
export type Texts = typeof en;
