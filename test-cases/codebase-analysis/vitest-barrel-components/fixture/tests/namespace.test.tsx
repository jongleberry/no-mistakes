import { expect, test } from "vitest";
import { Page } from "@/pages/namespace";

test("namespace", () => {
  expect(Page()).toBeTruthy();
});
