import { it } from "vitest";

it("out of scope", () => {
  expect(listBooks("published")).toHaveLength(1);
});
