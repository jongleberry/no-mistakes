import { screen } from "@testing-library/dom";
import { expect, test } from "vitest";

test("confirmation", () => {
  expect(
    // Only the final status should be visible.
    screen.getByText("Saved"),
  ).toBeDefined();
});
