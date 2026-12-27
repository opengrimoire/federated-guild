import { execFileSync } from "node:child_process";
import { readdirSync, readFileSync } from "node:fs";
import path from "node:path";

/** Licenses that can be part of an Apache-2.0 project. */
const ALLOWED = new Set([
  "0BSD",
  "Apache-2.0",
  "Apache-2.0 WITH LLVM-exception",
  "BSD-1-Clause",
  "BSD-2-Clause",
  "BSD-3-Clause",
  "BSL-1.0",
  "BlueOak-1.0.0",
  "CC0-1.0",
  "CDLA-Permissive-2.0",
  "ISC",
  "MIT",
  "MIT-0",
  "MIT-CMU",
  "MPL-2.0",
  "NCSA",
  "OFL-1.1",
  "PSF-2.0",
  "Python-2.0",
  "Unicode-3.0",
  "Unlicense",
  "Zlib",
]);

/** Tells whether an SPDX expression can be met with allowed licenses only. */
export function isAllowed(expression: string): boolean {
  const tokens = expression.replaceAll("/", " OR ").match(/\(|\)|[^\s()]+/gu) ?? [];
  let position = 0;
  const parseOr = (): boolean => {
    let result = parseAnd();
    while (tokens[position] === "OR") {
      position += 1;
      const right = parseAnd();
      result = result || right;
    }
    return result;
  };
  const parseAnd = (): boolean => {
    let result = parseUnit();
    while (tokens[position] === "AND") {
      position += 1;
      const right = parseUnit();
      result = result && right;
    }
    return result;
  };
  const parseUnit = (): boolean => {
    const token = tokens[position];
    position += 1;
    if (token === undefined) return false;
    if (token === "(") {
      const result = parseOr();
      position += 1;
      return result;
    }
    if (tokens[position] !== "WITH") return ALLOWED.has(token);
    const exception = tokens[position + 1] ?? "";
    position += 2;
    return ALLOWED.has(token) || ALLOWED.has(`${token} WITH ${exception}`);
  };
  return parseOr() && position === tokens.length;
}

interface PackageLicense {
  name: string;
  license: string;
}

function run(command: string, args: string[]): string {
  return execFileSync(command, args, {
    encoding: "utf8",
    maxBuffer: 256 * 1024 * 1024,
    shell: process.platform === "win32",
  });
}

function rustLicenses(): PackageLicense[] {
  const metadata = JSON.parse(run("cargo", ["metadata", "--format-version", "1", "--locked"])) as {
    packages: { name: string; version: string; license: string | null }[];
  };
  return metadata.packages.map(({ name, version, license }) => ({
    name: `${name}@${version}`,
    license: license ?? "",
  }));
}

function npmLicenses(): PackageLicense[] {
  const groups = JSON.parse(run("pnpm", ["licenses", "list", "--json", "--recursive"])) as Record<
    string,
    { name: string }[]
  >;
  return Object.entries(groups).flatMap(([license, packages]) =>
    packages.map(({ name }) => ({ name, license })),
  );
}

/** Classifiers of older Python packages that have no SPDX expression. */
const CLASSIFIERS = new Map([
  ["Apache Software License", "Apache-2.0"],
  ["BSD License", "BSD-3-Clause"],
  ["ISC License (ISCL)", "ISC"],
  ["MIT License", "MIT"],
  ["Mozilla Public License 2.0 (MPL 2.0)", "MPL-2.0"],
  ["Python Software Foundation License", "PSF-2.0"],
]);

/** Some packages write the classifier text in the license field. */
function licenseField(value: string | undefined): string {
  return CLASSIFIERS.get(value ?? "") ?? value ?? "";
}

/** Reads the license from the metadata file of an installed Python package. */
export function pythonLicense(metadata: string): PackageLicense {
  const header = metadata.split(/\r?\n\r?\n/u, 1)[0] ?? "";
  const field = (name: string): string | undefined =>
    new RegExp(`^${name}: (.+)$`, "mu").exec(header)?.[1]?.trim();
  const classifier = /^Classifier: License :: (?:OSI Approved :: )?(.+)$/mu.exec(header)?.[1]?.trim() ?? "";
  return {
    name: field("Name") ?? "unknown",
    license: field("License-Expression") ?? CLASSIFIERS.get(classifier) ?? licenseField(field("License")),
  };
}

function pythonLicenses(): PackageLicense[] {
  const library = "tools/oracle/.venv/lib";
  return readdirSync(library).flatMap((version) => {
    const packages = path.join(library, version, "site-packages");
    return readdirSync(packages)
      .filter((entry) => entry.endsWith(".dist-info"))
      .map((entry) => pythonLicense(readFileSync(path.join(packages, entry, "METADATA"), "utf8")));
  });
}

if (import.meta.main) {
  const sources = { rust: rustLicenses, npm: npmLicenses, python: pythonLicenses };
  for (const [source, read] of Object.entries(sources)) {
    const packages = read();
    const refused = packages.filter(({ license }) => !isAllowed(license));
    for (const { name, license } of refused) console.error(`${source}: ${name} has the license "${license}"`);
    if (refused.length > 0) process.exitCode = 1;
    else console.log(`Licenses of ${source}: ${String(packages.length)} packages, no problem`);
  }
}
