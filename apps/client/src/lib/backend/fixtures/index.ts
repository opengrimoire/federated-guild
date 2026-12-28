import type { Backend } from "../backend";
import { CoreError } from "../errors";
import type { FileView } from "../file";
import type { Group, Invited, Overview, Preferences, Situation, StudyLine } from "../types";
import { checkDraft, newDraft } from "./draft";
import { answered, openedFile } from "./file";
import { empty, groups, identifier, now, usual } from "./groups";
import { numbersPage, resultPage, sentPage, studyPage } from "./study";

// Example answers for the tests of the interface and for its images. A release does not have this folder.

const PREFERENCES = "preferences";
const COPY_KEY = "guildkey1-4f1c2a9be07d35886a1f0c3d7e92b45514c08fd6a37be2901c5d6f7a8b9c0d1e";

/** States of the core that a test or an image can ask for, with `?core=` in the address. */
const STATES: Readonly<Record<string, () => Overview | Promise<Overview>>> = {
  usual: () => usual,
  empty: () => empty,
  offline: () => ({
    ...usual,
    groups: groups.map((group, index) =>
      index === 0 ? { ...group, answered: now - 5 * 60 * 60, fault: { code: "unreachable" } } : group,
    ),
  }),
  loading: () => new Promise(() => undefined),
  /** The key is gone until the person uses a copy. */
  lost: () => {
    if (!isRestored) throw new CoreError({ code: "key_missing" });
    return usual;
  },
  /** The second try works, as when a person unlocks the keyring. */
  locked: () => {
    tries += 1;
    if (tries === 1) throw new CoreError({ code: "keyring" });
    return usual;
  },
};

let tries = 0;
let isRestored = false;
let overview = empty;
let file: FileView | undefined;
let tell: (overview: Overview) => void = () => undefined;

function change(next: Partial<Overview>): void {
  overview = { ...overview, ...next };
  tell(overview);
}

function changeLine(id: string, line: Partial<StudyLine>): void {
  change({ studies: overview.studies.map((study) => (study.id === id ? { ...study, ...line } : study)) });
}

function setSituation(id: string, situation: Situation): Promise<void> {
  const can_decide = situation.state === "declined";
  changeLine(id, { situation, can_decide, can_stop: situation.state === "approved", can_withdraw: false });
  return Promise.resolve();
}

function lineOf(id: string): StudyLine {
  const line = overview.studies.find((study) => study.id === id);
  if (!line) throw new CoreError({ code: "unknown" });
  return line;
}

const USUAL: Preferences = {
  language: null,
  theme: "system",
  zoom: 100,
  text_size: 100,
  motion: true,
  notifications: true,
  window: null,
};

function preferencesNow(): Preferences {
  const stored = localStorage.getItem(PREFERENCES);
  return stored === null ? USUAL : { ...USUAL, ...(JSON.parse(stored) as Partial<Preferences>) };
}

const INVITED: Invited = {
  group: identifier(3),
  name: "Hoteles de la costa",
  server: "https://hoteles.example/",
  organization: "Hotel Aurora",
  membership: "outside",
};

function newGroup(group: Partial<Group> & Pick<Group, "id" | "name" | "server">): Group {
  return {
    is_administrator: false,
    membership: "waiting",
    members: [],
    invited: [],
    answered: now,
    fault: null,
    ...group,
  };
}

const invitationFor = (name: string): string =>
  `guild1-${[...`${name}${COPY_KEY}`].map((letter) => (letter.codePointAt(0) ?? 0).toString(16)).join("")}`;

// The core answers later than the code that asks. A function that is `async` for this has nothing to wait for.
/* eslint-disable @typescript-eslint/require-await */
export const fixtureBackend: Backend = {
  preferences: async () => preferencesNow(),
  saveSetting: async ({ name, value }) => {
    localStorage.setItem(PREFERENCES, JSON.stringify({ ...preferencesNow(), [name]: value }));
  },
  about: async () => ({
    version: "0.1.0",
    folder: "/home/ana/.local/share/org.opengrimoire.guild",
    key: "keyring",
  }),
  showWindow: async () => undefined,
  followClosing: async (onclosing) => {
    // A test has no window to close.
    addEventListener("fixture:closing", onclosing);
  },
  minimizeWindow: async () => undefined,
  closeWindow: async () => undefined,
  followOverview: async (onchange) => {
    const name = new URLSearchParams(location.search).get("core") ?? "usual";
    const state = Object.hasOwn(STATES, name) ? STATES[name] : undefined;
    if (!state) throw new Error(`the example core has no state ${name}`);
    overview = await state();
    tell = onchange;
    tell(overview);
  },
  look: async () => undefined,

  readInvitation: async (text) => {
    if (!text.trim().startsWith("guild1-")) throw new CoreError({ code: "damaged_invitation" });
    return INVITED;
  },
  join: async () => {
    change({
      groups: [
        ...overview.groups,
        newGroup({ id: INVITED.group, name: INVITED.name, server: INVITED.server }),
      ],
    });
    return INVITED.group;
  },
  createGroup: async ({ server, name, organization }) => {
    if (!URL.canParse(server)) throw new CoreError({ code: "bad_address" });
    const id = identifier(10 + overview.groups.length);
    const members = organization === null ? [] : [organization];
    const membership = organization === null ? "outside" : "member";
    const group = newGroup({ id, name, server, is_administrator: true, membership, members });
    change({ groups: [...overview.groups, group] });
    return id;
  },
  invite: async (group, name) => {
    change({
      groups: overview.groups.map((known) =>
        known.id === group ? { ...known, invited: [...known.invited, name] } : known,
      ),
    });
    return invitationFor(name);
  },
  invitation: async (_, name) => invitationFor(name),

  makeCopy: async () => {
    change({ copy: { made: Math.floor(Date.now() / 1000), studies_after: 0 } });
    return COPY_KEY;
  },
  chooseCopy: async () => "federated-guild 2026-12-05.guildcopy",
  restore: async (key) => {
    if (key.trim() !== COPY_KEY) throw new CoreError({ code: "wrong_copy_key" });
    isRestored = true;
  },

  startDraft: async (_, template) => newDraft(template),
  checkDraft: async (group, draft) => {
    const members = overview.groups.find(({ id }) => id === group)?.members.length ?? 0;
    return checkDraft(draft, members);
  },
  propose: async (group, draft) => {
    const id = identifier(200 + overview.studies.length);
    const example = lineOf(identifier(104));
    change({ studies: [{ ...example, id, group, title: draft.title, approvals: 0 }, ...overview.studies] });
    return id;
  },

  study: async (id) => studyPage(lineOf(id)),
  decline: (id) => setSituation(id, { state: "declined" }),
  stop: (id) => setSituation(id, { state: "stopped", reason: "person" }),
  start: (id) => setSituation(id, { state: "running" }),
  withdraw: (id) => setSituation(id, { state: "failed", reason: "withdrawn" }),
  sentNumbers: async () => sentPage,
  result: async () => resultPage,
  exportResult: async () => true,
  exportNumbers: async () => true,

  openFile: async (study) => (file = openedFile(study)),
  file: async (study) => (file?.study === study ? file : null),
  answer: async (_, revision, answer) => {
    if (file?.revision !== revision) throw new CoreError({ code: "changed" });
    file = answered(file, answer);
    return file;
  },
  plannedNumbers: async () => numbersPage,
  approve: async (id) => {
    file = undefined;
    await setSituation(id, { state: "approved" });
  },
};
