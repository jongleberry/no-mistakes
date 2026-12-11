import { vi } from "vitest";

async function loadDormant() {
  return vi.importActual("../src/forecast");
}
