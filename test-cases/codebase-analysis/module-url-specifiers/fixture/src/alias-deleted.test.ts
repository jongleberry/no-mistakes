import { expect, it, vi } from "vitest";
import { start } from "./alias-deleted";

it("starts the worker", () => {
  vi.stubGlobal("Worker", class {});
  expect(start()).toBeDefined();
});
