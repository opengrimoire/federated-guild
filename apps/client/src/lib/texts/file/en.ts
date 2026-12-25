import type { DateOrder, Delimiter, Encoding } from "$lib/backend/file";

const example = (line: string, text: string): string =>
  text === "" ? `line ${line}` : `line ${line} (“${text}”)`;

/** English texts of the page that connects a file with a study. */
export const file = {
  title: "Connect a file",
  open: "Choose a file",
  other: "Choose another file",
  reading: "How the app reads it",
  encoding: "Letters",
  encodings: {
    utf8: "Unicode (UTF-8)",
    utf16_le: "Unicode (UTF-16)",
    utf16_be: "Unicode (UTF-16, other order)",
    windows1252: "Windows, western Europe",
    cp850: "MS-DOS, western Europe",
  } satisfies Record<Encoding, string>,
  delimiter: "Between the columns",
  delimiters: {
    tab: "Tab",
    semicolon: "Semicolon",
    pipe: "Vertical bar",
    comma: "Comma",
  } satisfies Record<Delimiter, string>,
  sheet: "Sheet",
  header: "Names of the columns",
  headerLine: (line: string): string => `In line ${line}`,
  noHeader: "The file has none",
  preview: "First lines of the file",
  line: "Line",
  unnamed: (number: string): string => `Column ${number}`,
  repeated: (name: string, number: string): string => `${name} (${number})`,
  connection: "What the study asks",
  choose: "Choose a column",
  date: "Date",
  parts: "Year and month in separate columns",
  year: "Year",
  month: "Month",
  day: "Day",
  noDay: "There is none",
  countRows: "Each row counts as one",
  allRows: (option: string): string => `All rows: ${option}`,
  factor: "Multiply by",
  factorNote: "For a column in another unit. Thousands need 1000.",
  factorError: "Write a positive number, with a point for the decimals.",
  orders: {
    day_first: "Day, month, year",
    month_first: "Month, day, year",
    year_first: "Year, month, day",
  } satisfies Record<DateOrder, string>,
  texts: {
    inFile: "In your file",
    rows: "Rows",
    use: "In the study",
    choose: "Choose",
    empty: "(empty)",
    leaveOut: "Leave out",
    keep: "Use",
    leaveOthers: "Leave out the ones without an answer",
    more: "Show more",
  },
  rows: "Rows of your file",
  report: {
    rows: "In the file",
    totals: "Totals, left out",
    equal: "Repeated, left out",
    without_date: "Without a date",
    filtered: "Left out by you",
    other_categories: "Of other categories",
    other_periods: "Of other months",
    used: "Used",
  },
  filter: "Leave out rows by a column",
  removeFilter: (column: string): string => `Use all rows of “${column}”`,
  answers: {
    confirm: "That is right",
    confirmed: "You said that it is right",
    point: "The point",
    comma: "The comma",
    zero: "Zero",
    missing: "No value",
    keep: "Use them",
    leave_out: "Leave them out",
    multiply: (factor: string): string => `Multiply by ${factor}`,
    chooseRows: "Choose which rows to use",
  },
  chosen: {
    mark: "Decimals after",
    dash: "A cell with only a dash",
    order: "Order of the date",
    totals: "Rows that could be totals",
    equal_rows: "Repeated rows",
  },
  missing: (count: number, text: string): string =>
    count === 1 ? "1 answer is missing" : `${text} answers are missing`,
  next: "Go on to the decision",
  example,
  some: (count: string, of: string, first: string): string => `${count} of ${of}, for example ${first}`,
  findings: {
    month_columns:
      "The names of the columns are months. The app needs one row for each month. Change the table in your spreadsheet, and choose the file again.",
    wider_rows: (rows: string): string =>
      `Rows with more cells than names: ${rows}. Maybe a comma inside a number divides it. Choose what is between the columns, or repair the file.`,
    extra_cells: (rows: string): string =>
      `Rows with empty cells after the last column: ${rows}. Look if each number is in its column.`,
    short_rows: (rows: string): string => `Rows that end before the last column: ${rows}.`,
    other_sheet: (expected: string, used: string): string =>
      `The file has no sheet “${expected}”, so the app reads “${used}”.`,
    similar_sheets: (sheets: string): string =>
      `Other sheets have the same columns, and the app does not read them: ${sheets}.`,
    unknown_sheets: (sheets: string): string =>
      `The file is so large that the app did not look at these sheets: ${sheets}.`,
    no_date: "Choose the column with the date of each row.",
    no_source: "The app did not find this in your file. Choose a column.",
    missing_column: (column: string): string => `The file has no column “${column}”.`,
    same_column: (column: string): string => `Two numbers of the study use the column “${column}”.`,
    changed_field:
      "The study describes this number in another way than the last time. Look if your column still fits.",
    unclear_numbers: (example: string): string => `What separates the decimals in ${example}?`,
    mixed_numbers: (point: string, comma: string): string =>
      `Some numbers have a point for the decimals and others a comma: ${point} and ${comma}. Repair them in the file, or use another column.`,
    unclear_marks: (one: string, other: string): string =>
      `What separates the decimals in ${one} and ${other}?`,
    mixed_units: (units: string): string =>
      `This column mixes units: ${units}. Repair the file, or use another column.`,
    other_unit: (found: string, unit: string): string =>
      `Your file says “${found}”, and the study asks for “${unit}”.`,
    factor: (factor: string, largest: string): string =>
      `Your largest number is ${largest}. In the unit of the study, it probably needs to be multiplied by ${factor}.`,
    larger: (largest: string): string =>
      `Your numbers are much larger than the last time. The largest one is ${largest}.`,
    smaller: (largest: string): string =>
      `Your numbers are much smaller than the last time. The largest one is ${largest}.`,
    dashes: (example: string): string =>
      `Some cells have only a dash, for example ${example}. What does it mean?`,
    not_numbers: (rows: string): string => `Rows without a number here: ${rows}. They have no value.`,
    missing_values: (count: string, of: string): string =>
      `Empty cells: ${count} of ${of}. They have no value.`,
    out_of_bounds: (count: string, of: string, limits: string, own: string): string =>
      `Numbers outside the limits of the study: ${count} of ${of}. The study accepts ${limits}, and yours go ${own}. The app leaves these numbers out.`,
    unclear_dates: (example: string): string => `What is the order of the date in ${example}?`,
    mixed_dates: (one: string, other: string): string =>
      `The dates do not have the same order: ${one} and ${other}. Repair them in the file, and choose it again.`,
    only_months: (example: string): string =>
      `The study needs the day of each row, and this column has only months, for example ${example}.`,
    number_dates: (days: string): string => `The dates are stored as numbers. The app reads them as ${days}.`,
    other_periods: (rows: string): string =>
      `Rows outside the months of the study: ${rows}. The app leaves them out.`,
    without_date: (rows: string): string =>
      `Rows without a date that the app can read: ${rows}. The app leaves them out.`,
    totals: (rows: string): string => `Rows that look like totals: ${rows}. The app leaves them out.`,
    maybe_totals: (rows: string): string => `Rows that could be totals: ${rows}. A total would count twice.`,
    cancelled: (column: string, rows: string): string =>
      `Rows that “${column}” marks as cancelled: ${rows}. The app uses them.`,
    equal_rows: (rows: string): string =>
      `Rows that are equal to an earlier one: ${rows}. They can be a mistake, or two cases with the same data.`,
    unknown_texts: "Choose what each text of your file is in the study.",
    unknown_filter_texts: "Choose which rows to use.",
    too_many_texts: (column: string): string =>
      `“${column}” has too many different texts to be a category. Use another column.`,
    no_rows: "The app cannot use any row of this file.",
    no_rows_between: (days: string): string =>
      `No row is inside the months of the study. The file goes ${days}.`,
    too_many_rows: (count: string, max: string): string =>
      `The file gives ${count} rows, and the study accepts at most ${max}.`,
    empty_periods: (periods: string): string => `There are no rows for ${periods}.`,
    partial_period: (period: string, days: string): string =>
      `${period} has no rows ${days}. Look if this time is complete in your file.`,
  },
  range: (first: string, last: string): string => `from ${first} to ${last}`,
};

export type FileTexts = typeof file;
