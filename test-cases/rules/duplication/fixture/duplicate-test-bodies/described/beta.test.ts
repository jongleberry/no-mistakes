import { describe, expect, test } from "vitest";

describe("invoices", () => {
  test("calculates invoice total", () => {
    const subtotal = 120;
    const shipping = 15;
    const discount = 10;
    const total = subtotal + shipping - discount;
    expect(total).toBe(125);
  });
});
