import type { Page } from "@playwright/test";

export async function runHook({ page }: { page: Page }) {
  await page.goto("/settings");
}

export async function runTest({ page }: { page: Page }) {
  await page.getByRole("heading", { name: "Settings" }).waitFor();
}
