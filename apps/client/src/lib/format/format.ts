const MINUTE = 60;
const HOUR = 60 * MINUTE;
const DAY = 24 * HOUR;
/** A distance below this has hours, because "1 day" can be almost two. */
const HOURS_UNTIL = 2 * DAY;

/** Writes numbers and times in the way of one language. The times of the core are seconds since 1970. */
export class Format {
  readonly #moment: Intl.DateTimeFormat;
  readonly #record: Intl.DateTimeFormat;
  readonly #day: Intl.DateTimeFormat;
  readonly #distance: Intl.RelativeTimeFormat;
  readonly #count: Intl.NumberFormat;
  readonly #sortable: Intl.DateTimeFormat;
  readonly #month: Intl.DateTimeFormat;
  readonly #shortMonth: Intl.DateTimeFormat;
  readonly #date: Intl.DateTimeFormat;
  readonly #list: Intl.ListFormat;
  readonly #order: Intl.Collator;
  readonly #locale: string;
  readonly #numbers = new Map<number, Intl.NumberFormat>();
  readonly #differences = new Map<number, Intl.NumberFormat>();

  constructor(locale: string, timeZone?: string) {
    const zone = timeZone === undefined ? {} : { timeZone };
    const moment = { ...zone, day: "numeric", month: "long", hour: "numeric", minute: "2-digit" } as const;
    this.#moment = new Intl.DateTimeFormat(locale, moment);
    this.#record = new Intl.DateTimeFormat(locale, { ...moment, year: "numeric" });
    this.#day = new Intl.DateTimeFormat(locale, { ...zone, day: "numeric", month: "long", year: "numeric" });
    this.#distance = new Intl.RelativeTimeFormat(locale, { numeric: "always" });
    this.#count = new Intl.NumberFormat(locale);
    // Sweden writes a date as year, month and day.
    this.#sortable = new Intl.DateTimeFormat("sv-SE", zone);
    this.#month = new Intl.DateTimeFormat(locale, { timeZone: "UTC", month: "long", year: "numeric" });
    this.#shortMonth = new Intl.DateTimeFormat(locale, { timeZone: "UTC", month: "short", year: "numeric" });
    this.#date = new Intl.DateTimeFormat(locale, {
      timeZone: "UTC",
      day: "numeric",
      month: "long",
      year: "numeric",
    });
    this.#list = new Intl.ListFormat(locale);
    this.#order = new Intl.Collator(locale, { numeric: true });
    this.#locale = locale;
  }

  /** A month with its year. The months count from 0. */
  month(year: number, month: number): string {
    return this.#month.format(Date.UTC(year, month));
  }

  /** A month with its year for a small place, such as the axis of a chart. */
  shortMonth(year: number, month: number): string {
    return this.#shortMonth.format(Date.UTC(year, month));
  }

  count(value: number): string {
    return this.#count.format(value);
  }

  /** A number with a fixed quantity of decimals, so that the numbers of a column line up. */
  number(value: number, decimals: number): string {
    const known = this.#numbers.get(decimals);
    const format =
      known ??
      new Intl.NumberFormat(this.#locale, {
        minimumFractionDigits: decimals,
        maximumFractionDigits: decimals,
      });
    if (!known) this.#numbers.set(decimals, format);
    return format.format(value);
  }

  /** A difference with its sign. The sign is a plain character, so a spreadsheet reads the number. */
  difference(value: number, decimals: number): string {
    const known = this.#differences.get(decimals);
    const format =
      known ??
      new Intl.NumberFormat(this.#locale, {
        minimumFractionDigits: decimals,
        maximumFractionDigits: decimals,
        signDisplay: "exceptZero",
      });
    if (!known) this.#differences.set(decimals, format);
    return format.format(value);
  }

  /** A decimal number that the core sends as text, with all its decimals. */
  decimal(text: string): string {
    return this.number(Number(text), text.split(".")[1]?.length ?? 0);
  }

  /** A date of a file, such as `2025-01-31`. */
  date(text: string): string {
    return this.#date.format(Date.parse(text));
  }

  /** Names in the order of a dictionary. */
  sorted(names: readonly string[]): readonly string[] {
    return names.toSorted(this.#order.compare);
  }

  /** Several names in one sentence. */
  list(names: readonly string[]): string {
    return this.#list.format(names);
  }

  /** A day and an hour near today, in the time zone of the computer. */
  moment(seconds: number): string {
    return this.#moment.format(seconds * 1000);
  }

  /** A day with its year and an hour, for something that a person reads years later. */
  recordMoment(seconds: number): string {
    return this.#record.format(seconds * 1000);
  }

  /** A day in the time zone of the computer, for the name of a file. Names in this order sort by time. */
  sortableDay(seconds: number): string {
    return this.#sortable.format(seconds * 1000);
  }

  /** A day with its year. */
  day(seconds: number): string {
    return this.#day.format(seconds * 1000);
  }

  /** The time from now until a moment, in days, hours or minutes. It never says more time than there is, and less than a minute has no words. */
  distance(seconds: number, now: number): string | undefined {
    const left = seconds - now;
    if (Math.abs(left) < MINUTE) return undefined;
    const [size, unit] =
      Math.abs(left) >= HOURS_UNTIL
        ? ([DAY, "day"] as const)
        : Math.abs(left) >= HOUR
          ? ([HOUR, "hour"] as const)
          : ([MINUTE, "minute"] as const);
    return this.#distance.format(Math.trunc(left / size), unit);
  }
}
