import type { Backend } from "./backend";
import { CoreError } from "./errors";
import type { Group, Overview, Preferences, StudyLine } from "./types";

// Example answers for the tests of the interface and for its images. A release does not have this file.

const DAY = 24 * 60 * 60;
const PREFERENCES = "preferences";

const identifier = (index: number): string => index.toString(16).padStart(64, "0");

/** Names that the project made up. */
const SHOPS = [
  "Panadería Marisol",
  "Café El Portal",
  "Artesanías Xóchitl",
  "Librería del Centro",
  "La Casa del Mezcal",
  "Textiles Oaxaqueños",
  "Chocolates Doña Rosa",
  "Joyería Monte Albán",
  "Mercería Lupita",
  "Vinos y Quesos Alameda",
  "Papelería Reforma",
  "Dulces Típicos Santo Domingo",
  "Zapatería El Paso",
  "Flores Jalatlaco",
  "Tienda Agua Clara",
  "Sombreros Tlacolula",
  "Cerámica Barro Negro",
  "Galería Cinco Señores",
  "Ropa Étnica Mitla",
  "Helados La Soledad",
  "Farmacia San Felipe",
];

const now = Math.floor(Date.now() / 1000);

const groups: readonly Group[] = [
  {
    id: identifier(1),
    name: "Comercios del centro histórico",
    server: "https://comercios.example/",
    is_administrator: false,
    membership: "member",
    members: SHOPS,
    invited: [],
    answered: now - 20,
    fault: null,
  },
  {
    id: identifier(2),
    name: "Red de oficinas de turismo",
    server: "https://turismo.example/",
    is_administrator: true,
    membership: "outside",
    members: SHOPS.slice(0, 6),
    invited: ["Hotel Aurora", "Posada San Pablo"],
    answered: now - 20,
    fault: null,
  },
];

function study(index: number, line: Partial<StudyLine> & Pick<StudyLine, "title" | "situation">): StudyLine {
  return {
    id: identifier(100 + index),
    group: identifier(1),
    deadline: now + 3 * DAY + 60,
    invited: SHOPS.length,
    required: 20,
    approvals: null,
    participants: null,
    can_decide: false,
    can_stop: false,
    can_start: false,
    can_withdraw: false,
    fault: null,
    ...line,
  };
}

const studies: readonly StudyLine[] = [
  study(1, {
    title: "¿Cuánto gasta en promedio cada cliente, por mes y tipo de tienda?",
    situation: { state: "proposed" },
    approvals: 17,
    can_decide: true,
  }),
  study(2, {
    title: "Ventas por hora de apertura",
    situation: { state: "running" },
    participants: 21,
    can_stop: true,
  }),
  study(3, {
    title: "Rotación del personal en 2025",
    situation: { state: "approved" },
    approvals: 12,
    can_stop: true,
  }),
  study(4, {
    title: "Visitantes por origen",
    group: identifier(2),
    situation: { state: "open" },
    approvals: 4,
    can_withdraw: true,
  }),
  study(5, { title: "Ventas mensuales de 2025", situation: { state: "done" }, participants: 21 }),
  study(6, {
    title: "Ventas mensuales sin temporada alta",
    situation: { state: "stopped", reason: "other_division" },
  }),
  study(7, {
    title: "Costo de la renta por metro cuadrado",
    situation: { state: "failed", reason: "too_few_approvals" },
  }),
  study(8, {
    title: "Horas de trabajo por semana",
    situation: { state: "missed" },
    deadline: now - 40 * DAY,
  }),
];

const usual: Overview = { groups, studies, fault: null };

/** States of the core that a test or an image can ask for, with `?core=` in the address. */
const STATES: Readonly<Record<string, () => Overview | Promise<Overview>>> = {
  usual: () => usual,
  empty: () => ({ groups: [], studies: [], fault: null }),
  offline: () => ({
    ...usual,
    groups: groups.map((group, index) =>
      index === 0 ? { ...group, answered: now - 5 * 60 * 60, fault: { code: "unreachable" } } : group,
    ),
  }),
  loading: () => new Promise(() => undefined),
};

let tries = 0;

async function overviewNow(): Promise<Overview> {
  const name = new URLSearchParams(location.search).get("core") ?? "usual";
  // The second try works, as when a person unlocks the keyring.
  if (name === "locked") {
    tries += 1;
    if (tries === 1) throw new CoreError({ code: "keyring" });
    return usual;
  }
  const state = Object.hasOwn(STATES, name) ? STATES[name] : undefined;
  if (!state) throw new Error(`the example core has no state ${name}`);
  return state();
}

function preferencesNow(): Preferences {
  const stored = localStorage.getItem(PREFERENCES);
  return stored === null ? { language: null, theme: "system" } : (JSON.parse(stored) as Preferences);
}

export const fixtureBackend: Backend = {
  preferences: () => Promise.resolve(preferencesNow()),
  saveSetting: ({ name, value }) => {
    localStorage.setItem(PREFERENCES, JSON.stringify({ ...preferencesNow(), [name]: value }));
    return Promise.resolve();
  },
  about: () =>
    Promise.resolve({
      version: "0.1.0",
      folder: "/home/ana/.local/share/org.opengrimoire.guild",
      key: "keyring",
    }),
  showWindow: () => Promise.resolve(),
  followOverview: async (onchange) => {
    onchange(await overviewNow());
  },
  look: () => Promise.resolve(),
};
