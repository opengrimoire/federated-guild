/** Characters that a name of a file cannot have on every system. */
const REFUSED = /[\p{Cc}\\/:*?"<>|]+/gu;
const LONGEST_NAME = 80;

/** Makes a name for a CSV file from the title of a study. */
export function tableName(title: string, other: string): string {
  const name = title
    .replace(REFUSED, " ")
    .replace(/\s+/gu, " ")
    .trim()
    .replace(/^[.\s]+/u, "");
  return `${Array.from(name).slice(0, LONGEST_NAME).join("").trim() || other}.csv`;
}
