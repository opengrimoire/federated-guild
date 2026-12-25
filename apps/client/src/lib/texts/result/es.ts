import type { ResultTexts } from "./en";

/** Spanish texts of the result of a study. */
export const result: ResultTexts = {
  title: "Resultado",
  you: "Tú",
  group: "Promedio del grupo",
  rows: "Promedio de todas las filas",
  most: "La mayoría",
  mostHelp: "¿cómo se calcula?",
  mostNote:
    "El promedio del grupo es el promedio de los promedios de las organizaciones, así que una grande no pesa más. La franja de color va de una desviación estándar por debajo a una por encima. Por lo común, unas dos de cada tres organizaciones quedan dentro.",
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
  save: "Guardar como CSV",
  saved: "Guardado.",
  fileName: "Resultado",
  file: {
    period: "Tiempo",
    measure: "Número",
    unit: "Unidad",
    organizations: "Organizaciones",
    rows: "Filas del grupo",
    all_rows: "Promedio de todas las filas",
    by_organization: "Promedio del grupo",
    deviation: "Desviación estándar entre organizaciones",
    own: "Tu promedio",
    own_rows: "Tus filas",
  },
};
