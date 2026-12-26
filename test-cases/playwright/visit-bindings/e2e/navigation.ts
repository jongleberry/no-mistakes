import type { Page } from "@playwright/test";

export async function openRoost(page: Page) {
  await page.goto("/roost");
}

function makeVisit() {
  return async (page: Page) => page.goto("/roost");
}

export const visit = makeVisit();

function makeLabel() {
  return (name: string) => name.toUpperCase();
}

export const label = makeLabel();

const makeCapture = () => async (page: Page) => page.screenshot();
export const capture = makeCapture();

const makeArrowVisit = () => async (page: Page) => page.goto("/roost");
export const arrowVisit = makeArrowVisit();
