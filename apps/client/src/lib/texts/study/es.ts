import type { StudyPageTexts } from "./en";

/** Spanish texts of the page of one study. */
export const study: StudyPageTexts = {
  asked: "Lo que se pide",
  rows: {
    record: "Cuenta cada fila",
    day: "Un número para cada día",
    week: "Un número para cada semana",
    month: "Un número para cada mes",
  },
  combines: {
    day: { sum: "Varias filas del mismo día se suman", mean: "Varias filas del mismo día se promedian" },
    week: {
      sum: "Varias filas de la misma semana se suman",
      mean: "Varias filas de la misma semana se promedian",
    },
    month: { sum: "Varias filas del mismo mes se suman", mean: "Varias filas del mismo mes se promedian" },
  },
  accepted: (low, high) => `Acepta de ${low} a ${high}`,
  commercial: "Marcado como precio, venta o costo",
  notCommercial: "No está marcado como precio, venta o costo",
  time: "Tiempo",
  times: {
    month: (first, last) => `Cada mes de ${first} a ${last}`,
    quarter: (first, last) => `Cada trimestre de ${first} a ${last}`,
    year: (first, last) => `Cada año de ${first} a ${last}`,
  },
  hidden: "Partes ocultas",
  enough: {
    record: (organizations, rows) =>
      `Las que tienen menos de ${organizations} organizaciones con al menos ${rows} filas`,
    day: (organizations, rows) =>
      `Las que tienen menos de ${organizations} organizaciones con al menos ${rows} días`,
    week: (organizations, rows) =>
      `Las que tienen menos de ${organizations} organizaciones con al menos ${rows} semanas`,
    month: (organizations, rows) =>
      `Las que tienen menos de ${organizations} organizaciones con al menos ${rows} meses`,
  },
  people: "Quién participa",
  group: "Grupo",
  server: "Servidor",
  invited: (count) => `${count} invitadas`,
  participants: (count) => `Participan ${count}`,
  unknownPeople: "Los nombres todavía no llegan.",
  stays: "Se queda en esta computadora",
  file: "Archivo",
  noFile:
    "Para decidir, conecta el archivo que tiene estos números. Antes de aprobar ves lo que saldría de aquí.",
  change: "Revisar la conexión",
  leaves: "Sale de esta computadora",
  most: "Como máximo estos números. Una parte sale solo cuando suficientes organizaciones tienen datos en ella. Cada número sale oculto con números al azar, así que el servidor solo puede leer el total del grupo.",
  otherParts: (count, text) =>
    count === 1
      ? "De la otra parte solo sale que no tienes datos."
      : `De las otras ${text} partes solo sale que no tienes datos.`,
  noParts: "Solo que no tienes datos en ninguna parte. El estudio no recibiría ningún número tuyo.",
  noData: "Sin datos",
  onlyCounted: "Solo que tienes suficientes datos",
  squaresNote: "Los cuadrados sirven para calcular qué tan distintas son las organizaciones.",
  moreParts: "Mostrar más partes",
  units: { record: "Filas", day: "Días", week: "Semanas", month: "Meses" },
  columns: {
    study: "Estudio",
    title: "Título",
    group: "Grupo",
    server: "Servidor",
    first_sent: "Salió el primer número",
    last_sent: "Salió el último número",
    period: "Tiempo",
    measure: "Número",
    unit: "Unidad",
    counted: "Contado",
    has_data: "Tiene datos",
    rows: "Filas",
    sum: "Suma",
    squares: "Suma de los cuadrados",
    average: "Promedio",
    average_square: "Cuadrado del promedio",
  },
  sees: "Quién ve qué",
  seers: {
    server: "Servidor",
    serverSees:
      "Quién participa, cuándo y desde qué dirección de red, este estudio, y los totales y conteos del grupo. No ve tus números.",
    members: "Organizaciones",
    membersSee:
      "Quién participa, y el resultado: los promedios, qué tan distintas son las organizaciones y cuántas hay. No ven tus números.",
    administrator: "Quien administra",
    administratorSees: "Lo mismo que las organizaciones, y cuántas aprobaron.",
  },
  exposed: "Lo que otros todavía pueden averiguar",
  unitWords: { record: "filas", day: "días", week: "semanas", month: "meses" },
  exposure: {
    others_together: () => "Si todas las demás organizaciones juntan sus números, pueden calcular los tuyos.",
    member_list: () =>
      "Alguien podría agregar organizaciones inventadas y dejar a la tuya como la única real. Revisa si conoces los nombres de las que participan.",
    counts: () =>
      "El grupo ve cuántas organizaciones tienen datos en cada parte. Junto con lo que ya saben, eso puede mostrar si la tuya tiene datos ahí. Si tu conexión se corta a la mitad del estudio, el cambio de estos conteos también lo muestra.",
    rows: (unit) => `El grupo ve el total de ${unit} de cada parte visible.`,
    large_member: (unit) =>
      `Si la mayoría de las cifras de una parte son de tu organización, el promedio que junta todo (${unit}) describe sobre todo a la tuya.`,
    participation: () => "El servidor y el grupo saben que participas.",
    helpers: () =>
      "Si el servidor y un tercio o más de las organizaciones se ponen de acuerdo en secreto, podrían leer tus números. Revisa quién opera el servidor y quién está en el grupo.",
  },
  approve: "Aprobar y participar",
  decline: "No participar",
  definition: "El texto exacto que apruebas",
  definitionNote:
    "Las computadoras comparan este texto, así que todas las organizaciones aprueban el mismo estudio. Sus números no llevan punto decimal, así que 2000000 puede ser 20,000.00.",
  identifier: "Identificador",
  stop: "Dejar de participar",
  stopTitle: "¿Dejar de participar?",
  stopNote:
    "Tu organización sale de este estudio y no recibe su resultado. No puede regresar a él. Los números que ya salieron todavía pueden contar en el resultado del grupo.",
  start: "Iniciar ahora",
  startTitle: "¿Iniciar con las organizaciones que están listas?",
  startNote: (ready, invited) =>
    `${ready} de ${invited} organizaciones están listas. Las demás quedan fuera de este estudio.`,
  startWithoutOwn: "La tuya tampoco está lista, porque no has aprobado. También queda fuera.",
  withdraw: "Retirar el estudio",
  withdrawTitle: "¿Retirar el estudio?",
  withdrawNote: "Termina para todo el grupo. Puedes proponerlo otra vez.",
  cancel: "Volver",
};
