import { expect, test } from "vitest";
import { Page } from "@/pages/timer";

test("timer", () => {
  expect(Page()).toBeTruthy();
});
