import { describe, it, expect } from "vitest";
let runs = 0;
it("budget", { retry: { count: 2, delay: 1 } }, () => expect(++runs).toBe(3));
describe("over budget", { retry: { count: 3, delay: 1 } }, () => {
  it("starts", () => expect(true).toBe(true));
});
