import { beforeEach, mock, test } from "bun:test";
import { load } from "./optional-lazy";
const setup = async () => {
  await Promise.resolve();
  mock.module("detached", () => ({}));
};
void setup();
beforeEach(() => {
  process.env.ON && mock.module("guarded", () => ({}));
});
test("uncertain", async () => {
  await load();
  await import("detached");
  await import("guarded");
  try { mock.module("attempt", () => ({})); } catch {}
  await import("attempt");
  await import("unrelated");
});
