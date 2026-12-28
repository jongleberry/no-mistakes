import { mock, test } from "bun:test";
test("possible exits", async () => {
  switch (process.env.MODE) {
    case "skip": return;
  }
  mock.module("switch-dep", () => ({}));
  await import("switch-dep");
});
test("nested return stays local", async () => {
  while (process.env.MODE) {
    const done = () => { return true; };
    if (done()) break;
  }
  mock.module("nested-dep", () => ({}));
  await import("nested-dep");
});
test("loop exit", async () => {
  for (const item of process.argv) {
    if (item) return;
  }
  mock.module("loop-dep", () => ({}));
  await import("loop-dep");
});
test("catch exit", async () => {
  try { JSON.parse(process.argv[0]); } catch { return; }
  mock.module("catch-dep", () => ({}));
  await import("catch-dep");
});
test("labeled exit", async () => {
  check: {
    if (process.env.MODE) break check;
    throw new Error("missing mode");
  }
  mock.module("label-dep", () => ({}));
  await import("label-dep");
});
