import { default as vt } from "vitest";
test("case", () => {
  const error = new Error("failure");
  vt.expect(error.message).toBe("failure");
});
const relay = vt;
vt.test("reads through a shadowed namespace name", () => {
  const vt = relay;
  const err = new Error("boom");
  vt.expect(err.message).toBe("boom");
});
