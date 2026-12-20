import { expect } from "vitest";

async function test() {
  const operation = startOperation();
  await release();
  await expect(operation).rejects.toThrow();
}
