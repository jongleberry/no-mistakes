import { expect, test } from "@playwright/test";

// The Vitest config excludes this file. The Playwright config runs it.
test("logs in", async () => {
  const { drawChart } = await import("../src/chart");
  expect(drawChart()).toBe("chart");
});
