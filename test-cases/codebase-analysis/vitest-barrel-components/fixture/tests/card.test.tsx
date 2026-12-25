import { expect, test } from "vitest";
import { Page } from "@/pages/card";

test("card", () => {
  expect(Page()).toBeTruthy();
});
