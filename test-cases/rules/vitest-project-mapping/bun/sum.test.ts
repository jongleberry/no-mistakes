import { test as check } from "bun:test";

check("addition", () => {
  if (1 + 1 !== 2) throw new Error("unexpected sum");
});
