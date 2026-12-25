import type { HistoryTexts } from "./en";

/** Spanish texts of the record of what left this computer. */
export const history: HistoryTexts = {
  none: "Ningún número ha salido de esta computadora.",
  left: (moment) => `Salió el ${moment}`,
  leftTitle: "Lo que salió de esta computadora",
  look: "Ver el registro",
  study: "Ver el estudio",
  purpose: "Para qué",
  approved: "Aprobado",
  counts: "Si hay suficientes datos en cada parte",
  values: "Tus números en las partes con suficientes organizaciones",
  again: (what) => `${what}, por segunda vez`,
  numbers: (count, text) => (count === 1 ? "1 número" : `${text} números`),
  protected:
    "Estos son tus números antes de protegerlos. Cada uno salió oculto con números al azar, así que el servidor solo puede leer el total del grupo. Las cantidades son mayores que las tablas, porque las partes sin datos tuyos salen como ceros, y un número más por cada parte dice si tienes datos en ella.",
  noParts: "Solo que no tienes datos en ninguna parte.",
  fileName: (title) => `Lo que salió, ${title}`,
};
