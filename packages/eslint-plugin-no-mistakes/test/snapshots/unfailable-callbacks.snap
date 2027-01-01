import { it, test, expect } from "vitest";
import { screen } from "@testing-library/react";
it.each`name`("row", () => { expect(screen.getByText("Row")).toBeDefined(); });
test.extend({})("extended", () => { expect(screen.getByText("Extended")).toBeDefined(); });
{ const test = custom.test;
  test("local", () => { expect(screen.getByText("Local")).toBeDefined(); });
}
custom.forEach(() => { expect(screen.getByText("Custom")).toBeDefined(); });
it("normal", () => { expect(screen.getByText("Normal")).toBeDefined(); });
const cases = ["Named"];
cases.forEach(name => { expect(screen.getByText(name)).toBeDefined(); });
["Literal"].forEach(name => { expect(screen.getByText(name)).toBeDefined(); });
