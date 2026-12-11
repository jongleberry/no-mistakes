import { vi } from "vitest";

async function loadMock() {
  return vi.importMock("../src/forecast");
}

await loadMock();
