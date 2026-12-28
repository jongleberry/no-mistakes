import { test } from "@playwright/test";
import { navigateTo } from "../nav.mts";

async function printAndNavigate(page, label, path) {
  console.log(label);
  await navigateTo(page, path);
}

test("printed template label before a path", async ({ page }) => {
  await printAndNavigate(page, `settings${process.env.SUFFIX}`, "/profile");
});

test("partly unreadable relative template before a path", async ({ page }) => {
  await navigateTo(page, `settings${process.env.SUFFIX}`, "/profile");
});
