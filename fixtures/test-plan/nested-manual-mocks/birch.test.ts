import { test, vi } from "vitest";

test("local clock", () => {
  vi.unmock("./clock");
  vi.mock("./clock", () => ({ default: 1 }));
});

test("unrelated receiver", () => {
  const vi = { mock: (name: string) => name };
  vi.mock("./clock");
});
