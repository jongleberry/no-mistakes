import * as playwright from "@playwright/test";
import { expect as check } from "@playwright/test";
import { api, clients } from "../api";
import { expect, retry, test, verify } from "./fixtures";

// These objects set a timeout of their own, which is not an assertion timeout.
test.describe.configure({ mode: "parallel", timeout: 5_000 });
test.describe.configure({ mode: "serial", timeout: 60_000 });
api.configure({ timeout: 5_000 });
api.configure({ timeout: 60_000 });
clients.orders.configure({ baseURL: "/api", timeout: 60_000 });
playwright.test.describe.configure({ timeout: 60_000 });

// The file does not show that these are Playwright's expect.
verify.configure({ timeout: 60_000 });
clients.expect.configure({ timeout: 60_000 });

export const slowFixture = expect.configure({ timeout: 60_000 }); // report
export const slowCheck = check.configure({ timeout: 60_000 }); // report
export const slowNamespace = playwright.expect.configure({ timeout: 60_000 }); // report
export const quickFixture = expect.configure({ timeout: 5_000 });
export const quickCheck = check.configure({ timeout: 5_000 });
export const quickNamespace = playwright.expect.configure({ timeout: 5_000 });

test("retries a block for a bounded time", async ({ page }) => {
  await expect(async () => {
    await expect(page.getByRole("row")).toHaveCount(3);
  }).toPass({ timeout: 60_000 });
  await retry(() => page.reload()).toPass({ timeout: 60_000 });
});
