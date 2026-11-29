import { default as vt } from "vitest";
vt.test("case", () => {
  const error = new Error("failure");
  expect(error.message).toBe("failure");
});
