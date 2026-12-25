import type { ResultTexts } from "./en";

/** Spanish texts of the result of a study. */
export const result: ResultTexts = {
  title: "Resultado",
  you: "Tú",
  group: "Promedio del grupo",
  all: {
    record: "Promedio de todas las filas",
    day: "Promedio de todos los días",
    week: "Promedio de todas las semanas",
    month: "Promedio de todos los meses",
  },
  most: "La mayoría",
  mostHelp: "¿cómo se calcula?",
  mostNote:
    "El promedio del grupo es el promedio de los promedios de las organizaciones, así que una grande no pesa más. Una organización cuenta en una parte solo cuando tiene suficientes datos ahí. La franja de color va de una desviación estándar por debajo a una por encima. Por lo común, unas dos de cada tres organizaciones quedan dentro.",
  range: (low, high) => `${low} a ${high}`,
  difference: "Tu diferencia",
  share: (percent, sign) => (sign === 0 ? "casi igual" : `${percent}% ${sign > 0 ? "más" : "menos"}`),
  points: (value) => `${value} puntos porcentuales`,
  over: {
    month: (count, text) =>
      count === 1 ? "En el único mes con ambos números" : `En los ${text} meses con ambos números`,
    quarter: (count, text) =>
      count === 1 ? "En el único trimestre con ambos números" : `En los ${text} trimestres con ambos números`,
    year: (count, text) =>
      count === 1 ? "En el único año con ambos números" : `En los ${text} años con ambos números`,
  },
  side: (sign, some) =>
    `Estás por ${sign > 0 ? "encima" : "debajo"} en ${some === undefined ? "todos" : `${some} de ellos`}.`,
  far: "Con una diferencia tan grande, revisa que tu columna signifique lo mismo que en el estudio.",
  organizations: (count) => `${count} organizaciones`,
  organizationsFrom: (least, most) => `De ${least} a ${most} organizaciones`,
  tooFew: "Muy pocos participantes",
  tooFewIn: (periods) => `Muy pocos participantes: ${periods}`,
  hiddenParts: (count, text) =>
    count === 1 ? "1 parte tiene muy pocos participantes" : `${text} partes tienen muy pocos participantes`,
  others: "Partes sin tus números",
  noOwn: "Este resultado no tiene ningún número de tu organización.",
  noOwnHere: "No tienes número aquí",
  table: "Tabla",
  columns: {
    period: "Tiempo",
    own: "Tú",
    group: "Grupo",
    low: "La mayoría va de",
    high: "a",
    difference: "Tu diferencia",
    organizations: "Organizaciones",
  },
  fileName: "Resultado",
  file: {
    period: "Tiempo",
    measure: "Número",
    unit: "Unidad",
    organizations: "Organizaciones",
    by_organization: "Promedio del grupo",
    deviation: "Desviación estándar entre organizaciones",
    own: "Tu promedio",
    difference: "Tu diferencia",
  },
  fileRows: {
    record: { rows: "Filas del grupo", own_rows: "Tus filas" },
    day: { rows: "Días del grupo", own_rows: "Tus días" },
    week: { rows: "Semanas del grupo", own_rows: "Tus semanas" },
    month: { rows: "Meses del grupo", own_rows: "Tus meses" },
  },
};
