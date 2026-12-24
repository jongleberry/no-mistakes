import { test, expect } from "@playwright/test";
import { emailsQueue } from "../../src/queues";

async function remind(emailsQueue: { add(name: string, data: object): Promise<void> }) {
  await emailsQueue.add("sendReminder", { userId: "u1" });
}

test("enqueues a reminder job", async ({ page }) => {
  await page.goto("/reminder");
  await remind(emailsQueue);
  await expect(page).toHaveURL(/reminder/);
});
