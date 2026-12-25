import { expect, it } from "vitest";
import { mail } from "./mail";

it("returns a value", () => {
  expect(mail(2)).toBeGreaterThan(0);
});
