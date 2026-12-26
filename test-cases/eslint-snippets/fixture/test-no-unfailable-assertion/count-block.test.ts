import { expect, test } from "vitest";
import { screen } from "@testing-library/react";

test("finch", () => {
  {
    expect.assertions(1);
  }
  expect(screen.getByText("Finch")).toBeDefined();
});

test("wren", () => {
  if (screen) expect.hasAssertions();
  ["Wren"].forEach((name) => {
    expect(screen.getByText(name)).toBeTruthy();
  });
});

test("lark", () => {
  expect(screen.getByText("Lark")).toBeDefined();
});
