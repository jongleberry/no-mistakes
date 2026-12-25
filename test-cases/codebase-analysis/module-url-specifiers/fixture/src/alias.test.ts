import { expect, it, vi } from "vitest";
import { start } from "./alias";

it("starts the worker", () => {
  vi.stubGlobal("Worker", class {});
  expect(start()).toBeDefined();
});
