import { expect, test } from "@playwright/test";
import { IMPORTED_TIMEOUT } from "./timeouts";

const SECOND = 1000;
const SLOW = 60 * SECOND;
const QUICK = 5 * SECOND;
const SLOWEST = SLOW;
let changing = 60_000;
changing = 5_000;

const slowExpect = expect.configure({ timeout: 60_000 }); // report
const quickExpect = expect.configure({ timeout: 5_000 });
const softExpect = expect.configure({ soft: true });

test("shows the orders", async ({ page }) => {
  const rows = page.getByRole("row");
  await expect(rows).toHaveCount(3, { timeout: SLOW }); // report
  await expect(rows).toHaveCount(3, { timeout: SLOWEST }); // report
  await expect(rows).toHaveCount(3, { timeout: 60 * 1000 }); // report
  await expect(rows).toHaveCount(3, { timeout: SECOND * SECOND }); // report
  await expect(rows).toHaveCount(3, { timeout: QUICK + 6_000 }); // report
  await expect(rows).toHaveCount(3, { timeout: SLOW - 1 }); // report
  await expect(rows).toHaveCount(3, { timeout: SLOW / 2 }); // report
  await expect(async () => expect(await rows.count()).toBe(3)).toPass({ timeout: 60_000 }); // report

  await expect(rows).toHaveCount(3, { timeout: QUICK });
  await expect(rows).toHaveCount(3, { timeout: 5 * 1000 });
  await expect(rows).toHaveCount(3, { timeout: SLOW / 6 });
  await expect(async () => expect(await rows.count()).toBe(3)).toPass({ timeout: 5_000 });
  await expect(async () => expect(await rows.count()).toBe(3)).toPass();
  await slowExpect(rows).toHaveCount(3);
  await quickExpect(rows).toHaveCount(3);
  await softExpect(rows).toHaveCount(3);
});

// The rule does not judge a number it cannot read in this file.
test("uses a timeout from elsewhere", async ({ page }, testInfo) => {
  const rows = page.getByRole("row");
  await expect(rows).toHaveCount(3, { timeout: IMPORTED_TIMEOUT });
  await expect(rows).toHaveCount(3, { timeout: testInfo.timeout * 2 });
  await expect(rows).toHaveCount(3, { timeout: changing });
  await expect(rows).toHaveCount(3, { timeout: SLOW % 7 });
  await expect(rows).toHaveCount(3, { timeout: Number("60000") });
  await expect(rows).toHaveCount(3, { timeout: "60000" as never });
});
