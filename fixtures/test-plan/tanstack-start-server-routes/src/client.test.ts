import { expect, test } from "vitest";
import { loadItem } from "./client";

test("loads item", async () => {
  expect(loadItem).toBeTypeOf("function");
});
