import { expect, it, vi } from "vitest";
import { openEditor } from "./openEditor";

vi.mock("@acme/chart", () => ({ Chart: () => null }));

it("loads the editor", async () => {
  expect(await openEditor()).toBeTypeOf("function");
});
