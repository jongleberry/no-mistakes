import { screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";

describe("throwing-query direct", () => {
  it("checks a direct getByText call", () => {
    expect(screen.getByText("x")).toBeDefined();
  });
});
