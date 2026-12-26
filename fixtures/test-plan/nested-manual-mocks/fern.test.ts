import { describe, test, vi } from "vitest";

describe("fern", () => {
  vi.mock("./clock");
  test("uses the clock", () => import("./clock"));
});
