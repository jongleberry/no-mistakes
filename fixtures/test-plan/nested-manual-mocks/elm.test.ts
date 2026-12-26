import { test, vi } from "vitest";

test("elm", () => {
  vi?.mock("./clock");
  return import("./clock");
});
