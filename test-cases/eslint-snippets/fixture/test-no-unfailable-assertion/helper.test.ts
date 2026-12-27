import { expect, test } from "vitest";
import { screen } from "@testing-library/react";

function checkLabel() {
  expect(screen.getByText("Save")).toBeDefined();
}

test("label", () => {
  expect.assertions(1);
  checkLabel();
});
