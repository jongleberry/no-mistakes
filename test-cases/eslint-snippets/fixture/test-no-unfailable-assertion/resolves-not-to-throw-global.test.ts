declare function loadResult(): Promise<unknown>;

export async function globalResolvesNotToThrow() {
  // Positive case (non-Error primitive literal still cannot fail under Jest or Vitest globals)
  await expect(Promise.resolve("ok")).resolves.not.toThrow();

  // Near-misses (allowed: unimported global expect may be Jest, where Error values fail .not.toThrow())
  await expect(Promise.resolve(new Error("unexpected"))).resolves.not.toThrow();
  await expect(loadResult()).resolves.not.toThrow();
}