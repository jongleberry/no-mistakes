import { vi } from "vitest";

export async function runConsumer() {
  return vi.importActual("@fixture/scanner");
}
