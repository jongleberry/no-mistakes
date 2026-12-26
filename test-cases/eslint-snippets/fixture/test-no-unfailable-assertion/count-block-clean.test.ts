import { expect, test } from "vitest";
import { screen } from "@testing-library/react";

test("finch", () => {
  {
    expect.assertions(1);
  }
  expect(screen.getByText("Finch")).toHaveTextContent("Finch");
});

test("wren", () => {
  if (screen) expect.hasAssertions();
  ["Wren"].forEach((name) => {
    expect(screen.getByText(name)).toHaveTextContent("Wren");
  });
});

test("lark", () => {
  screen.getByText("Lark");
});
