import { expect, test } from "vitest";
import { Page } from "@/pages/clock";

test("clock", () => {
  expect(Page()).toBeTruthy();
});
