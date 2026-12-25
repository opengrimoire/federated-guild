import { expect, it } from "vitest";
import { tableName } from "./fileName";

it("a name of a file has no character that a system refuses", () => {
  expect(tableName('¿Ventas: 2025/2026? "prueba"', "Result")).toBe("¿Ventas 2025 2026 prueba.csv");
  expect(tableName("../..", "Result")).toBe("Result.csv");
  expect(tableName("x".repeat(300), "Result")).toHaveLength(84);
});
