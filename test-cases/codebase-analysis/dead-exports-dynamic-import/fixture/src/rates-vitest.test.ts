import { expect, test, vi } from "vitest";
import { ratesTotal } from "./rates-total";

vi.mock(import("./rates"), async (importOriginal) => ({
  ...(await importOriginal()),
  fetchRate: async () => 5,
}));

test("total", async () => {
  expect(await ratesTotal()).toBe(10);
});
