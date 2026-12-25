import { expect, test } from "vitest";
import { Route } from "./route.svelte";

test("back returns to each earlier view, and the same view twice counts once", () => {
  const route = new Route();
  expect(route.open({ area: "groups" }, 300)).toBe(true);
  expect(route.open({ area: "groups" }, 10)).toBe(false);
  expect(route.open({ area: "settings" }, 20)).toBe(true);
  expect(route.back()).toBe(20);
  expect(route.view).toEqual({ area: "groups" });
  expect(route.back()).toBe(300);
  expect(route.view).toEqual({ area: "studies" });
  expect(route.back()).toBeUndefined();
  expect(route.view).toEqual({ area: "studies" });
});

test("a finished step cannot be opened again with back", () => {
  const route = new Route();
  route.open({ area: "groups" });
  route.open({ area: "groups", page: "create" });
  route.finish({ area: "groups" });
  expect(route.view).toEqual({ area: "groups" });
  expect(route.back()).toBe(0);
  expect(route.view).toEqual({ area: "studies" });
});

test("back leaves a step also when nothing was before it", () => {
  const route = new Route();
  route.finish({ area: "groups", page: "join" });
  expect(route.back()).toBe(0);
  expect(route.view).toEqual({ area: "groups" });
});

test("back opens no page of a finished step that has several", () => {
  const route = new Route();
  route.open({ area: "groups" });
  route.open({ area: "groups", page: "propose", group: "a" });
  route.open({ area: "groups", page: "propose", group: "a", template: "spend" });
  route.finish({ area: "studies" });
  route.back();
  expect(route.view).toEqual({ area: "groups" });
});
