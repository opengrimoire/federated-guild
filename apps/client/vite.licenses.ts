import { execFileSync } from "node:child_process";
import { readdirSync, readFileSync } from "node:fs";
import path from "node:path";
import type { Plugin } from "vite";
import type { Licenses } from "./src/licenses.d.ts";

/** The interface imports this name. No file has it. */
const NAME = "virtual:licenses";
/** The build tool leaves names with this start to the plugin that made them. */
const RESOLVED = `\0${NAME}`;
const APP = "federated-guild";
/** Names of the files that a package must keep with its copies. */
const LICENSE_FILE = /^(?:licen[sc]es?|copying|copyright|notice|unlicense)(?:[.-]|$)/iu;
/** The Tauri command sets the target when it builds a package. */
const TARGET = "TAURI_ENV_TARGET_TRIPLE";

/** A package that is part of the app, before its texts are joined with those of the others. */
interface Shipped {
  readonly name: string;
  readonly version: string;
  readonly license: string;
  readonly address: string | undefined;
  readonly folder: string;
}

interface CrateMetadata {
  readonly packages: readonly {
    readonly id: string;
    readonly name: string;
    readonly version: string;
    readonly license: string | null;
    readonly repository: string | null;
    readonly source: string | null;
    readonly manifest_path: string;
  }[];
  readonly resolve: {
    readonly nodes: readonly {
      readonly id: string;
      readonly deps: readonly {
        readonly pkg: string;
        readonly dep_kinds: readonly { readonly kind: string | null }[];
      }[];
    }[];
  };
}

/** Groups of packages by license, as `pnpm licenses` prints them. */
type PackageGroups = Readonly<
  Record<
    string,
    readonly {
      readonly name: string;
      readonly versions: readonly string[];
      readonly paths: readonly string[];
      readonly homepage?: string;
    }[]
  >
>;

function run(command: string, args: readonly string[]): string {
  return execFileSync(command, args, {
    encoding: "utf8",
    maxBuffer: 256 * 1024 * 1024,
    shell: process.platform === "win32",
  });
}

/** Returns the system that the app is built for. */
function target(): string {
  const host = /^host: (.+)$/mu.exec(run("rustc", ["-vV"]))?.[1];
  const found = process.env[TARGET] ?? host;
  if (found === undefined) throw new Error("rustc does not tell its host");
  return found.trim();
}

/** Lists the crates that are linked into the app. Tools and tests are not part of it. */
function crates(): Shipped[] {
  const args = ["metadata", "--format-version", "1", "--locked", "--filter-platform", target()];
  const { packages, resolve } = JSON.parse(run("cargo", args)) as CrateMetadata;
  const nodes = new Map(resolve.nodes.map((node) => [node.id, node]));
  const linked = new Set<string>();
  const open = packages.filter(({ name }) => name === APP).map(({ id }) => id);
  for (let id = open.pop(); id !== undefined; id = open.pop()) {
    if (linked.has(id)) continue;
    linked.add(id);
    const used = nodes.get(id)?.deps.filter(({ dep_kinds }) => dep_kinds.some(({ kind }) => kind === null));
    open.push(...(used ?? []).map(({ pkg }) => pkg));
  }
  return packages
    .filter(({ id, source }) => linked.has(id) && source !== null)
    .map(({ name, version, license, repository, manifest_path }) => ({
      name,
      version,
      license: license ?? "",
      address: repository ?? undefined,
      folder: path.dirname(manifest_path),
    }));
}

/** Lists the packages of the interface. */
function modules(): Shipped[] {
  const groups = JSON.parse(run("pnpm", ["licenses", "list", "--json", "--prod"])) as PackageGroups;
  return Object.entries(groups).flatMap(([license, packages]) =>
    packages.flatMap(({ name, versions, paths, homepage }) =>
      paths.map((folder, position) => ({
        name,
        version: versions[position] ?? "",
        license,
        address: homepage,
        folder,
      })),
    ),
  );
}

/** Reads the license files of a package. A package can also keep those of its parts one folder deeper. */
function licenseTexts(folder: string, isDeep = false): string[] {
  return readdirSync(folder, { withFileTypes: true }).flatMap((entry) => {
    const place = path.join(folder, entry.name);
    if (entry.isDirectory()) return isDeep || entry.name === "node_modules" ? [] : licenseTexts(place, true);
    return entry.isFile() && LICENSE_FILE.test(entry.name) ? [readFileSync(place, "utf8").trim()] : [];
  });
}

/** Reads every license once. Many packages have the same text with other line breaks. */
function collect(): Licenses {
  const texts: string[] = [];
  const known = new Map<string, number>();
  const packages = [...modules(), ...crates()]
    .sort((one, other) => one.name.localeCompare(other.name, "en"))
    .map(({ folder, address, ...shipped }) => {
      const places = licenseTexts(folder).map((text) => {
        const key = text.replaceAll(/\s+/gu, " ");
        const place = known.get(key) ?? texts.push(text) - 1;
        known.set(key, place);
        return place;
      });
      return { ...shipped, address: address ?? null, texts: [...new Set(places)] };
    });
  return { packages, texts };
}

/** Puts the licenses of all parts of the app in a module, which the interface loads only to show them. */
export function licenses(): Plugin {
  let content: string | undefined;
  return {
    name: "licenses",
    resolveId: (name) => (name === NAME ? RESOLVED : undefined),
    load(name) {
      if (name !== RESOLVED) return undefined;
      content ??= JSON.stringify(collect());
      // A large object is faster to read from a text.
      return `export default JSON.parse(${JSON.stringify(content)});`;
    },
  };
}
