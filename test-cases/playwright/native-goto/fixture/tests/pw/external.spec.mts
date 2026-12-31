import { test } from "@playwright/test";
import { router } from "example-browser";

test("external destination", async () => {
  await router.goto("/blue", "/red");
});
