import type { Answer, ColumnRef, FileView, Finding, FindingView } from "../file";

const column = (name: string): ColumnRef => ({ name, number: 1 });

const COLUMNS = [
  { column: column("Fecha"), examples: ["02/01/2025", "03/01/2025", "04/01/2025"] },
  { column: column("Departamento"), examples: ["Alimentos", "Bebidas"] },
  { column: column("Ticket promedio"), examples: ["$182.50", "$176.00", "-"] },
  { column: column("Clientes"), examples: ["41", "38", "52"] },
];

const LINES = [
  ["Ventas Panadería Marisol", "", "", ""],
  ["Fecha", "Departamento", "Ticket promedio", "Clientes"],
  ["02/01/2025", "Alimentos", "$182.50", "41"],
  ["03/01/2025", "Alimentos", "$176.00", "38"],
  ["04/01/2025", "Bebidas", "$64.20", "52"],
  ["05/01/2025", "Alimentos", "-", "0"],
  ["06/01/2025", "Alimentos", "$191.75", "44"],
];

const change = (finding: Finding): FindingView => ({ finding, need: "change", is_confirmed: false });
const confirm = (finding: Finding): FindingView => ({ finding, need: "confirm", is_confirmed: false });
const note = (finding: Finding): FindingView => ({ finding, need: "nothing", is_confirmed: false });

export function openedFile(study: string): FileView {
  return {
    study,
    revision: 1,
    name: "ventas 2025.csv",
    format: { kind: "text", encoding: "windows1252", delimiter: "comma" },
    header: { kind: "line", line: 2 },
    columns: COLUMNS,
    lines: LINES.map((cells, index) => ({ line: index + 1, cells })),
    mapping: {
      choices: { encoding: null, delimiter: null, sheet: null, header: null },
      date: { kind: "column", column: column("Fecha"), order: null },
      fields: {
        spend: {
          source: {
            kind: "column",
            column: column("Ticket promedio"),
            mark: null,
            factor: "1",
            dash: null,
          },
          unit: "MXN",
          meaning: "El ticket promedio del día, con impuestos",
          combine: "mean",
        },
      },
      segments: {
        kind: {
          kind: "column",
          column: column("Departamento"),
          texts: { Alimentos: "food" },
        },
      },
      filters: [],
      totals: null,
      equal_rows: null,
    },
    suggested: { spend: [column("Ticket promedio")], kind: [column("Departamento")] },
    dates: [column("Fecha")],
    report: {
      rows: 371,
      used: 359,
      totals: 12,
      equal: 0,
      without_date: 0,
      filtered: 0,
      other_categories: 0,
      other_periods: 0,
      days: { first: "2025-01-02", last: "2025-12-31" },
      order: "day_first",
      marks: { spend: "point" },
    },
    findings: [
      change({ kind: "unknown_texts", segment: "kind", texts: [["Bebidas", 48]], count: 1 }),
      change({ kind: "dashes", field: "spend", example: { line: 6, text: "-" } }),
      confirm({
        kind: "totals",
        rows: { count: 12, of: 371, first: { line: 33, text: "Total enero" } },
        dated: 0,
      }),
      note({ kind: "empty_periods", periods: ["2025-09"] }),
    ],
    is_ready: false,
  };
}

/** Findings that one choice answers. */
function isAnswered({ finding }: FindingView, answer: Answer): boolean {
  switch (answer.kind) {
    case "field":
      return "field" in finding && finding.field === answer.field;
    case "segment":
      return "segment" in finding && finding.segment === answer.segment;
    default:
      return finding.kind === answer.kind;
  }
}

function changedMapping({ mapping }: FileView, answer: Answer): FileView["mapping"] {
  switch (answer.kind) {
    case "read":
      return { ...mapping, choices: answer.choices };
    case "date":
      return { ...mapping, date: answer.source };
    case "field": {
      const known = mapping.fields[answer.field];
      if (!answer.source || !known) return mapping;
      return {
        ...mapping,
        fields: { ...mapping.fields, [answer.field]: { ...known, source: answer.source } },
      };
    }
    case "segment":
      return answer.source
        ? { ...mapping, segments: { ...mapping.segments, [answer.segment]: answer.source } }
        : mapping;
    case "filters":
      return { ...mapping, filters: answer.filters };
    case "totals":
      return { ...mapping, totals: answer.keep };
    case "equal_rows":
      return { ...mapping, equal_rows: answer.keep };
    case "confirm":
      return mapping;
  }
}

/** A simple form of what the core does with a choice. */
export function answered(file: FileView, answer: Answer): FileView {
  const findings =
    answer.kind === "confirm"
      ? file.findings.map((view) =>
          JSON.stringify(view.finding) === JSON.stringify(answer.finding)
            ? { ...view, is_confirmed: true }
            : view,
        )
      : file.findings.filter((view) => !isAnswered(view, answer));
  return {
    ...file,
    revision: file.revision + 1,
    mapping: changedMapping(file, answer),
    findings,
    is_ready: findings.every(({ need, is_confirmed }) => need === "nothing" || is_confirmed),
  };
}
