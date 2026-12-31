import { test } from "@playwright/test";

test("items", async () => {
  await fetch("/api/items");
});
