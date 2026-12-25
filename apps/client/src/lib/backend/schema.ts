/** Reads a value of unknown shape, or throws a {@link SchemaError}. */
export type Schema<T> = (value: unknown, path: string) => T;

/** The type that a schema returns. */
export type Infer<S> = S extends Schema<infer T> ? T : never;

/** An answer of the core does not have the shape that the interface expects. */
export class SchemaError extends Error {
  override readonly name = "SchemaError";

  constructor(path: string, expected: string) {
    super(`${path || "the answer"} is not ${expected}`);
  }
}

export const string: Schema<string> = (value, path) => {
  if (typeof value !== "string") throw new SchemaError(path, "a text");
  return value;
};

export const boolean: Schema<boolean> = (value, path) => {
  if (typeof value !== "boolean") throw new SchemaError(path, "true or false");
  return value;
};

/** The answer of a command that only does something. */
export const nothing: Schema<void> = (value, path) => {
  if (value !== null) throw new SchemaError(path, "empty");
};

export const integer: Schema<number> = (value, path) => {
  if (typeof value !== "number" || !Number.isSafeInteger(value)) throw new SchemaError(path, "an integer");
  return value;
};

/** A text of a certain form, for example a date. */
export function text(pattern: RegExp, expected: string): Schema<string> {
  return (value, path) => {
    const read = string(value, path);
    if (!pattern.test(read)) throw new SchemaError(path, expected);
    return read;
  };
}

/** One of a few fixed words. */
export function oneOf<const T extends string>(...words: readonly T[]): Schema<T> {
  return (value, path) => {
    const found = words.find((word) => word === value);
    if (found === undefined) throw new SchemaError(path, words.join(" or "));
    return found;
  };
}

export function nullable<T>(schema: Schema<T>): Schema<T | null> {
  return (value, path) => (value === null ? null : schema(value, path));
}

export function array<T>(schema: Schema<T>): Schema<readonly T[]> {
  return (value, path) => {
    if (!Array.isArray(value)) throw new SchemaError(path, "a list");
    return value.map((item: unknown, index) => schema(item, `${path}[${String(index)}]`));
  };
}

/** A list of exactly two values. */
export function pair<A, B>(first: Schema<A>, second: Schema<B>): Schema<readonly [A, B]> {
  return (value, path) => {
    if (!Array.isArray(value) || value.length !== 2) throw new SchemaError(path, "a pair");
    return [first(value[0], `${path}[0]`), second(value[1], `${path}[1]`)];
  };
}

type Fields = Readonly<Record<string, Schema<unknown>>>;
type Shape<F extends Fields> = { readonly [K in keyof F]: Infer<F[K]> };

function isRecord(value: unknown): value is Readonly<Record<string, unknown>> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

/** An object with exactly these fields. A field that nobody described is an error too. */
export function object<F extends Fields>(fields: F): Schema<Shape<F>> {
  return (value, path) => {
    if (!isRecord(value)) throw new SchemaError(path, "an object");
    const unknown = Object.keys(value).find((key) => !Object.hasOwn(fields, key));
    if (unknown !== undefined) throw new SchemaError(`${path}.${unknown}`, "a known field");
    const read = Object.entries(fields).map(([key, schema]) => [key, schema(value[key], `${path}.${key}`)]);
    return Object.fromEntries(read) as Shape<F>;
  };
}

/** One of several objects. The field `tag` tells which one. */
export function variant<V extends Readonly<Record<string, Schema<unknown>>>>(
  tag: string,
  variants: V,
): Schema<Infer<V[keyof V]>> {
  return (value, path) => {
    const name = isRecord(value) ? value[tag] : undefined;
    const schema = typeof name === "string" && Object.hasOwn(variants, name) ? variants[name] : undefined;
    if (!schema) throw new SchemaError(`${path}.${tag}`, Object.keys(variants).join(" or "));
    return schema(value, path) as Infer<V[keyof V]>;
  };
}

/** One of several objects. Those of `names` have only the field `tag`, and the others have more. */
export function tagged<
  const K extends string,
  const N extends string,
  V extends Readonly<Record<string, Schema<unknown>>>,
>(tag: K, names: readonly N[], variants: V): Schema<Readonly<Record<K, N>> | Infer<V[keyof V]>> {
  const simple = object({ [tag]: oneOf(...names) }) as Schema<Readonly<Record<K, N>>>;
  const complex = variant(tag, variants);
  return (value, path) => {
    const name = isRecord(value) ? value[tag] : undefined;
    return names.some((known) => known === name) ? simple(value, path) : complex(value, path);
  };
}

/** A number that can have a fraction. */
export const number: Schema<number> = (value, path) => {
  if (typeof value !== "number" || !Number.isFinite(value)) throw new SchemaError(path, "a number");
  return value;
};

/** An object where the person or the study chose the names. */
export function record<T>(schema: Schema<T>): Schema<Readonly<Record<string, T>>> {
  return (value, path) => {
    if (!isRecord(value)) throw new SchemaError(path, "an object");
    return Object.fromEntries(
      Object.entries(value).map(([key, item]) => [key, schema(item, `${path}.${key}`)]),
    );
  };
}
