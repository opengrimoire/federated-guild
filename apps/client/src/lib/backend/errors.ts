import { type Fault, fault as readFault } from "./types";

/** The core could not do something. The interface has a sentence for each fault. */
export class CoreError extends Error {
  override readonly name = "CoreError";

  constructor(readonly fault: Fault) {
    super(fault.code);
  }
}

/** Reads what a command threw. Something that is not a fault of the core stays as it is. */
export function readError(thrown: unknown): unknown {
  if (typeof thrown !== "object" || thrown === null || !("code" in thrown)) return thrown;
  try {
    return new CoreError(readFault(thrown, "fault"));
  } catch (error) {
    return error;
  }
}

/** Returns the fault of an error. An error of the interface itself has none, and it goes to the console. */
export function faultOf(error: unknown): Fault | undefined {
  if (error instanceof CoreError) return error.fault;
  console.error(error);
  return undefined;
}
