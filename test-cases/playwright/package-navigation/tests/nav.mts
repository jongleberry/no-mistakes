import { navigateTo as inner } from "@vouchington/playwright";

export async function navigateTo(...args) {
  await inner(...args);
}

export async function openPage(...args) {
  await inner(...args);
}
