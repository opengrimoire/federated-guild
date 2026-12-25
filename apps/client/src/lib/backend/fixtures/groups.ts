import type { Group, Overview, StudyLine } from "../types";

const HOUR = 60 * 60;
const DAY = 24 * 60 * 60;

export const identifier = (index: number): string => index.toString(16).padStart(64, "0");

/** Names that the project made up. */
export const SHOPS = [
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

export const now = Math.floor(Date.now() / 1000);

export const groups: readonly Group[] = [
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
    first_period: "2025-01",
    last_period: "2025-12",
    deadline: now + 3 * DAY + 60,
    invited: SHOPS.length,
    required: 20,
    approvals: null,
    participants: null,
    work: null,
    sent: null,
    can_decide: false,
    can_stop: false,
    can_start: false,
    can_withdraw: false,
    fault: null,
    ...line,
  };
}

export const studies: readonly StudyLine[] = [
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
    work: { sum: "values", attempt: "first", exchange: "confirm", end: now + 11 * HOUR + 60 },
    sent: now - 50,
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
  study(5, {
    title: "Ventas mensuales de 2025",
    situation: { state: "done" },
    participants: 21,
    sent: now - 12 * DAY,
  }),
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

export const usual: Overview = {
  groups,
  studies,
  copy: { made: now - 20 * DAY, studies_after: 1 },
  fault: null,
};

export const empty: Overview = {
  groups: [],
  studies: [],
  copy: { made: null, studies_after: 0 },
  fault: null,
};
