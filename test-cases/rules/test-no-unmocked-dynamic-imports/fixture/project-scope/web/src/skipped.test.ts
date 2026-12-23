import { expect, test } from "vitest";

// The runner config excludes this file.
test("draws a chart", async () => {
  const { drawChart } = await import("./chart");
  expect(drawChart()).toBe("chart");
});
