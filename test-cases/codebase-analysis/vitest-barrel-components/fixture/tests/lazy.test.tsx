import { expect, test } from "vitest";
import { Page } from "@/pages/lazy";

test("lazy", () => {
  expect(Page()).toBeTruthy();
});
