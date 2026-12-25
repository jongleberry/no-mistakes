import { expect, test } from "vitest";
import { Page } from "@/pages/axis";

test("axis", () => {
  expect(Page()).toBeTruthy();
});
