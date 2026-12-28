import { navigateTo as inner } from "@vouchington/playwright";

export async function navigateTo(page, path) {
  await inner(page, path);
}

export async function openPage(...args) {
  await inner(...args);
}
