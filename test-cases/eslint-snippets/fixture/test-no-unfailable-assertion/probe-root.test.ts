// @vitest-environment jsdom
import { within } from "@testing-library/dom";
import "@testing-library/jest-dom/vitest";
import { expect, test } from "vitest";

test.each([false, true])("attachment %s", (attached) => {
  const panel = document.createElement("aside");
  panel.textContent = "Forecast";
  if (attached) document.body.append(panel);
  expect(within(panel).getByText("Forecast")).toBeDefined();
});
