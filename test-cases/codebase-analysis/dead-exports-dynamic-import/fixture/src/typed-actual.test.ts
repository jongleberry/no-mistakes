import { vi } from "vitest";

vi.mock("./price", async () => ({
  ...(await vi.importActual<typeof import("./price")>("./price")),
  price: () => 5,
}));
