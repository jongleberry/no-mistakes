import { expect, test } from "vitest";

// Only the file name says that this is a test file.
test("draws a chart", async () => {
  const { drawChart } = await import("./chart");
  expect(drawChart()).toBe("chart");
});
