import { expect, test } from "vitest";
import { Page } from "@/pages/notice";

test("notice", () => {
  expect(Page()).toBeTruthy();
});
