import { expect, test } from "vitest";
import { Page } from "@/pages/relative";

test("relative", () => {
  expect(Page()).toBeTruthy();
});
