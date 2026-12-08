import { expect } from "@jest/globals";

declare function loadResult(): Promise<unknown>;

export async function jestResolvesNotToThrow() {
  // Positive case (non-Error primitive literal cannot trigger Jest's Error check)
  await expect(Promise.resolve("ok")).resolves.not.toThrow();

  // Near-misses (allowed under Jest because fulfilled Error values fail .not.toThrow())
  await expect(Promise.resolve(new Error("unexpected"))).resolves.not.toThrow();
  await expect(loadResult()).resolves.not.toThrow();
}
