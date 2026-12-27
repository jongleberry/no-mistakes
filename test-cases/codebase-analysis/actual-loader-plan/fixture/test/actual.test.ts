import { it, vi } from "vitest";
it("x", async () => {
  const v = await vi.importActual("../src/m");
});
