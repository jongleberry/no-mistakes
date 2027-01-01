// @vitest-environment jsdom
import { screen } from "@testing-library/dom";
import { expect, test } from "vitest";

test("forecast heading", () => {
  document.body.innerHTML = "<h2>Forecast</h2>";
  expect(screen.getByText("Forecast")).toBeDefined();
});
