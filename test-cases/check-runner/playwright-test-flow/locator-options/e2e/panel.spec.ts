import { expect, test } from "@playwright/test";
import { DynamicPanel, QuotedPanel, TemplatePanel } from "../panels";

test("quoted name without checks", async ({ page }) => {
  const panel = new QuotedPanel(page);
  await panel.open();
});

test("template name without checks", async ({ page }) => {
  const panel = new TemplatePanel(page);
  await panel.open();
});

test("quoted name with checks", async ({ page }) => {
  const panel = new QuotedPanel(page);
  await panel.open();
  await expect(panel.heading).toBeVisible();
  await panel.heading.click();
});

test("template name with checks", async ({ page }) => {
  const panel = new TemplatePanel(page);
  await panel.open();
  await expect(panel.heading).toBeVisible();
  await panel.heading.click();
});

test("substitution in the name", ({ page }) => {
  new DynamicPanel(page);
});
