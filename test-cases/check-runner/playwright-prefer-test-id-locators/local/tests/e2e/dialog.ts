import type { Locator } from "@playwright/test";

export async function inDialog(action: (dialog: Locator) => Promise<void>) {
  await action(currentDialog);
}

declare const currentDialog: Locator;

export const toolkit = { beforeEach: inDialog };
