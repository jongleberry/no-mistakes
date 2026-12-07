import { screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";

describe("throwing-query bound", () => {
  it("checks a variable-bound getByRole call", () => {
    const button = screen.getByRole("button");
    expect(button).toBeDefined();
  });
});
