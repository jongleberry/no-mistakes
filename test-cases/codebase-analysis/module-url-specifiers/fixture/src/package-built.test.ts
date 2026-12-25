import { expect, it, vi } from "vitest";
import { start } from "./package-built";

it("starts the worker", () => {
  vi.stubGlobal("Worker", class {});
  expect(start()).toBeDefined();
});
