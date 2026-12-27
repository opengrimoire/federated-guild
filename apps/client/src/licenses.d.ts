/** A package that is part of the app. */
export interface ShippedPackage {
  readonly name: string;
  readonly version: string;
  /** SPDX expression. */
  readonly license: string;
  /** Page of its source code. */
  readonly address: string | null;
  /** Positions of its license texts. A few packages have none. */
  readonly texts: readonly number[];
}

/** The packages of the app with their licenses. `vite.licenses.ts` collects them. */
export interface Licenses {
  readonly packages: readonly ShippedPackage[];
  readonly texts: readonly string[];
}
