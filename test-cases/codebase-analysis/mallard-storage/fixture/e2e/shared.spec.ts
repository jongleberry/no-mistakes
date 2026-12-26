import { test, expect } from "@playwright/test";
import { origins } from "./colours";
test("shared", async () => {
  expect(origins).toEqual([]);
});
