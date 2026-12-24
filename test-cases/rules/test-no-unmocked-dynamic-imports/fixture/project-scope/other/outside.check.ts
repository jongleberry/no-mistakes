import { expect, test } from "vitest";

// A test file outside the project of the rule entry.
test("draws a chart", async () => {
  const { drawChart } = await import("../web/src/chart");
  expect(drawChart()).toBe("chart");
});
