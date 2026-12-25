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
  accepted: (low, high) => `Acepta de ${low} a ${high}`,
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
  most: "Como máximo estos números, y protegidos. Una parte sale solo cuando suficientes organizaciones tienen datos en ella.",
  otherParts: (count, text) =>
    count === 1
      ? "De otra parte, solo que no tienes datos."
      : `De otras ${text} partes, solo que no tienes datos.`,
  noParts: "Solo que no tienes datos en ninguna parte. El estudio no recibiría ningún número tuyo.",
  noData: "Sin datos",
  onlyCounted: "Solo que tienes suficientes datos",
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
    administratorSees: "Lo mismo que las organizaciones, y quién aprobó.",
  },
  exposed: "Lo que otros todavía pueden averiguar",
  unitWords: { record: "filas", day: "días", week: "semanas", month: "meses" },
  exposure: {
    others_together: () => "Si todas las demás organizaciones juntan sus números, pueden calcular los tuyos.",
    member_list: () =>
      "Unas organizaciones inventadas podrían dejar sola a la tuya en el grupo. Revisa si conoces los nombres de arriba.",
    counts: () =>
      "El grupo ve cuántas organizaciones tienen datos en cada parte. Junto con lo que ya saben, eso puede mostrar si la tuya tiene datos ahí.",
    rows: (unit) => `El grupo ve el total de ${unit} de cada parte visible.`,
    large_member: (unit) =>
      `Si la mayoría de las cifras de una parte son de tu organización, el promedio que junta todo (${unit}) describe sobre todo a la tuya.`,
    participation: () => "El servidor y el grupo saben que participas.",
    helpers: () =>
      "Las organizaciones que ayuden al servidor pueden debilitar tu protección. Esta necesita que sean menos de un tercio del grupo.",
  },
  approve: "Aprobar y participar",
  decline: "No participar",
  definition: "El texto exacto que apruebas",
  identifier: "Identificador",
  stop: "Dejar de participar",
  stopTitle: "¿Dejar de participar?",
  stopNote: "Tu organización sale de este estudio y no recibe su resultado. No puede regresar a él.",
  start: "Iniciar ahora",
  startTitle: "¿Iniciar con las organizaciones que están listas?",
  startNote: (ready, invited) =>
    `${ready} de ${invited} organizaciones están listas. Las demás quedan fuera de este estudio.`,
  withdraw: "Retirar el estudio",
  withdrawTitle: "¿Retirar el estudio?",
  withdrawNote: "Termina para todo el grupo. Puedes proponerlo otra vez.",
  cancel: "Volver",
};
