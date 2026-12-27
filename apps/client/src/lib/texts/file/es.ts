import type { FileTexts } from "./en";

/** Spanish texts of the page that connects a file with a study. */
export const file: FileTexts = {
  title: "Conectar un archivo",
  open: "Elegir un archivo",
  other: "Elegir otro archivo",
  reading: "Cómo lo lee la aplicación",
  encoding: "Letras",
  encodings: {
    utf8: "Unicode (UTF-8)",
    utf16_le: "Unicode (UTF-16)",
    utf16_be: "Unicode (UTF-16, otro orden)",
    windows1252: "Windows, Europa occidental",
    cp850: "MS-DOS, Europa occidental",
  },
  delimiter: "Entre las columnas",
  delimiters: { tab: "Tabulador", semicolon: "Punto y coma", pipe: "Barra vertical", comma: "Coma" },
  sheet: "Hoja",
  header: "Nombres de las columnas",
  headerLine: (line) => `En la línea ${line}`,
  noHeader: "El archivo no tiene",
  preview: "Primeras líneas del archivo",
  line: "Línea",
  unnamed: (number) => `Columna ${number}`,
  repeated: (name, number) => `${name} (${number})`,
  connection: "Lo que pide el estudio",
  choose: "Elige una columna",
  date: "Fecha",
  parts: "Año y mes en columnas separadas",
  year: "Año",
  month: "Mes",
  day: "Día",
  noDay: "No hay",
  countRows: "Cada fila cuenta como uno",
  allRows: (option) => `Todas las filas: ${option}`,
  factor: "Multiplicar por",
  factorNote: "Para una columna en otra unidad. Los miles necesitan 1000.",
  factorError: "Escribe un número positivo, con punto para los decimales.",
  orders: {
    day_first: "Día, mes, año",
    month_first: "Mes, día, año",
    year_first: "Año, mes, día",
  },
  texts: {
    inFile: "En tu archivo",
    rows: "Filas",
    use: "En el estudio",
    choose: "Elige",
    empty: "(vacío)",
    leaveOut: "Dejar fuera",
    keep: "Usar",
    leaveOthers: "Dejar fuera los que no tienen respuesta",
    more: "Mostrar más",
  },
  rows: "Filas de tu archivo",
  report: {
    rows: "En el archivo",
    totals: "Totales, fuera",
    equal: "Repetidas, fuera",
    without_date: "Sin fecha",
    filtered: "Las que dejaste fuera",
    other_categories: "De otras categorías",
    other_periods: "De otros meses",
    used: "Usadas",
  },
  filter: "Dejar fuera filas según una columna",
  removeFilter: (column) => `Usar todas las filas de “${column}”`,
  answers: {
    confirm: "Es correcto",
    confirmed: "Dijiste que es correcto",
    point: "El punto",
    comma: "La coma",
    zero: "Cero",
    missing: "Sin valor",
    keep: "Usarlas",
    leave_out: "Dejarlas fuera",
    multiply: (factor) => `Multiplicar por ${factor}`,
    chooseRows: "Elegir qué filas usar",
  },
  chosen: {
    mark: "Decimales después de",
    dash: "Una celda con solo un guion",
    order: "Orden de la fecha",
    totals: "Filas que podrían ser totales",
    equal_rows: "Filas repetidas",
  },
  missing: (count, text) => (count === 1 ? "Falta 1 respuesta" : `Faltan ${text} respuestas`),
  next: "Continuar a la decisión",
  example: (line, text) => (text === "" ? `la línea ${line}` : `la línea ${line} (“${text}”)`),
  some: (count, of, first) => `${count} de ${of}, por ejemplo ${first}`,
  findings: {
    month_columns:
      "Los nombres de las columnas son meses. La aplicación necesita una fila para cada mes. Cambia la tabla en tu hoja de cálculo y elige el archivo otra vez.",
    wider_rows: (rows) =>
      `Filas con más celdas que nombres: ${rows}. Tal vez una coma dentro de un número lo divide. Elige qué hay entre las columnas, o corrige el archivo.`,
    extra_cells: (rows) =>
      `Filas con celdas vacías después de la última columna: ${rows}. Revisa si cada número está en su columna.`,
    short_rows: (rows) => `Filas que terminan antes de la última columna: ${rows}.`,
    other_sheet: (expected, used) =>
      `El archivo no tiene la hoja “${expected}”, así que la aplicación lee “${used}”.`,
    similar_sheets: (sheets) =>
      `Otras hojas tienen las mismas columnas, y la aplicación no las lee: ${sheets}.`,
    unknown_sheets: (sheets) =>
      `El archivo es tan grande que la aplicación no revisó estas hojas: ${sheets}.`,
    no_date: "Elige la columna con la fecha de cada fila.",
    no_source: "La aplicación no encontró esto en tu archivo. Elige una columna.",
    missing_column: (column) => `El archivo no tiene la columna “${column}”.`,
    same_column: (column) => `Dos números del estudio usan la columna “${column}”.`,
    changed_field:
      "El estudio describe este número de otra forma que la última vez. Revisa si tu columna todavía corresponde.",
    unclear_numbers: (example) => `¿Qué separa los decimales en ${example}?`,
    mixed_numbers: (point, comma) =>
      `Unos números tienen punto para los decimales y otros tienen coma: ${point} y ${comma}. Corrígelos en el archivo, o usa otra columna.`,
    unclear_marks: (one, other) => `¿Qué separa los decimales en ${one} y ${other}?`,
    mixed_units: (units) => `Esta columna mezcla unidades: ${units}. Corrige el archivo, o usa otra columna.`,
    other_unit: (found, unit) => `Tu archivo dice “${found}”, y el estudio pide “${unit}”.`,
    factor: (factor, largest) =>
      `Tu número más grande es ${largest}. Para la unidad del estudio, probablemente hay que multiplicarlo por ${factor}.`,
    larger: (largest) => `Tus números son mucho más grandes que la última vez. El más grande es ${largest}.`,
    smaller: (largest) =>
      `Tus números son mucho más pequeños que la última vez. El más grande es ${largest}.`,
    dashes: (example) => `Algunas celdas tienen solo un guion, por ejemplo ${example}. ¿Qué significa?`,
    not_numbers: (rows) => `Filas sin un número aquí: ${rows}. Quedan sin valor.`,
    missing_values: (count, of) => `Celdas vacías: ${count} de ${of}. Quedan sin valor.`,
    out_of_bounds: (count, of, limits, own) =>
      `Números fuera de los límites del estudio: ${count} de ${of}. El estudio acepta ${limits}, y los tuyos van ${own}. La aplicación deja fuera estos números.`,
    unclear_dates: (example) => `¿Qué orden tiene la fecha en ${example}?`,
    mixed_dates: (one, other) =>
      `Las fechas no tienen el mismo orden: ${one} y ${other}. Corrígelas en el archivo y elígelo otra vez.`,
    only_months: (example) =>
      `El estudio necesita el día de cada fila, y esta columna solo tiene meses, por ejemplo ${example}.`,
    number_dates: (days) =>
      `Las fechas están guardadas como números. La aplicación las lee como fechas ${days}.`,
    other_periods: (rows) => `Filas fuera de los meses del estudio: ${rows}. La aplicación las deja fuera.`,
    without_date: (rows) =>
      `Filas sin una fecha que la aplicación pueda leer: ${rows}. La aplicación las deja fuera.`,
    totals: (rows) => `Filas que parecen totales: ${rows}. La aplicación las deja fuera.`,
    maybe_totals: (rows) => `Filas que podrían ser totales: ${rows}. Un total contaría dos veces.`,
    cancelled: (column, rows) =>
      `Filas que “${column}” marca como canceladas: ${rows}. La aplicación las usa.`,
    equal_rows: (rows) =>
      `Filas iguales a una anterior: ${rows}. Pueden ser un error, o dos casos con los mismos datos.`,
    unknown_texts: "Elige qué es en el estudio cada texto de tu archivo.",
    unknown_filter_texts: "Elige qué filas usar.",
    too_many_texts: (column) =>
      `“${column}” tiene demasiados textos distintos para ser una categoría. Usa otra columna.`,
    no_rows: "La aplicación no puede usar ninguna fila de este archivo.",
    no_rows_between: (days) => `Ninguna fila está dentro de los meses del estudio. El archivo va ${days}.`,
    too_many_rows: (count, max) => `El archivo da ${count} filas, y el estudio acepta ${max} como máximo.`,
    empty_periods: (periods) => `No hay filas para ${periods}.`,
    partial_period: (period, days) =>
      `${period} no tiene filas ${days}. Revisa si ese tiempo está completo en tu archivo.`,
  },
  range: (first, last) => `de ${first} a ${last}`,
};
