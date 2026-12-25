import { expect, test } from "vitest";
import { Route } from "./route.svelte";

test("back returns to each earlier view, and the same view twice counts once", () => {
  const route = new Route();
  route.open({ area: "groups" });
  route.open({ area: "groups" });
  route.open({ area: "settings" });
  route.back();
  expect(route.view).toEqual({ area: "groups" });
  route.back();
  expect(route.view).toEqual({ area: "studies" });
  route.back();
  expect(route.view).toEqual({ area: "studies" });
});
