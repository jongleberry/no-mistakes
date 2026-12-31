const { test } = require("@playwright/test");

test("items", async () => {
  await fetch("/api/items");
});
