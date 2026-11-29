import { default as vt } from "vitest";
test("case", () => {
  const error = new Error("failure");
  vt.expect(error.message).toBe("failure");
});
