import { vi } from "vitest";

vi.mock("./depot", async () => {
  const actual: typeof import("./depot") = await vi.importActual("./depot");
  return { ...actual, count: () => 5 };
});
