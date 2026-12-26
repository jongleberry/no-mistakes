import { expect, test } from "vitest";
import { Page } from "../src/Page.mjs";

test("page", () => {
  expect(Page({ items: [] })).toBeTruthy();
});
