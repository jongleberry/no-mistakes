import { expect, test } from "vitest";
import { title } from "../src/pages/orders";

test("names the page", () => {
  expect(title).toBe("Orders");
});
