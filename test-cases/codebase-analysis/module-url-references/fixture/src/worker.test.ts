import { expect, it, vi } from "vitest";
import { startResize } from "./worker";

it("starts a worker", () => {
  vi.stubGlobal("Worker", class {});
  expect(startResize()).toBeDefined();
});
