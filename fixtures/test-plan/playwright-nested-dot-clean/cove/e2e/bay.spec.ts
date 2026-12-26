import { test, expect } from "@playwright/test";

test("bay", () => {
  expect("bay").toHaveLength(3);
});
