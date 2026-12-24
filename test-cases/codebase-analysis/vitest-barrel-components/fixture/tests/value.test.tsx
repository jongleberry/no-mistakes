import { expect, test } from "vitest";
import { Page } from "@/pages/value";

test("value", () => {
  expect(Page()).toBeTruthy();
});
