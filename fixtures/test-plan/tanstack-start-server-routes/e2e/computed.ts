import { test as base } from "@playwright/test";

export const test = base.extend<{ setup: void }>({
  setup: async ({ request }, use) => {
    await request.get(process.env.API_PATH!);
    await use();
  },
});
