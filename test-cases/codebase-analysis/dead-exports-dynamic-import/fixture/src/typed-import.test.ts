import { vi } from "vitest";

vi.mock(import("./price"), async (importOriginal) => {
  const actual = await importOriginal<typeof import("./price")>();
  return { ...actual, price: () => 5 };
});
