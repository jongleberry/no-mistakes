import { test } from "@playwright/test";
import { visit } from "@/visit";
test("home", async ({ page }) => { await visit(page); });
