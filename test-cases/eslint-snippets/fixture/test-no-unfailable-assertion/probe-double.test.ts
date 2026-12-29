// @vitest-environment jsdom
import { screen } from "@testing-library/dom";
import { expect, test } from "vitest";

test("missing query result", () => {
  Object.assign(screen, { getByText: () => undefined });
  expect(screen.getByText("Forecast")).toBeDefined();
});
