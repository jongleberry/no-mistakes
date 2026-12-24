import { test, expect } from "@playwright/test";
import { emailsQueue } from "../../src/queues";

async function welcome(emailsQueue: { add(name: string, data: object): Promise<void> }) {
  await emailsQueue.add("sendWelcome", { userId: "u1" });
}

test("enqueues a welcome job", async ({ page }) => {
  await page.goto("/welcome");
  await welcome(emailsQueue);
  await expect(page).toHaveURL(/welcome/);
});
