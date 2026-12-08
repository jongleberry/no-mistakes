import { expect } from "vitest";

declare const ids: string[];
declare function invalidate(ids: string[]): Promise<void>;
declare function work(): void;

export async function resolvesNotToThrowCases() {
  // Positive cases (resolves-not-to-throw)
  await expect(invalidate(ids)).resolves.not.toThrow();
  await expect(invalidate(ids)).resolves.not.toThrowError();
  await expect(Promise.resolve("ok")).resolves.not.toThrow();

  const pending = invalidate(ids);
  await expect(pending).resolves.not.toThrow();
  await expect((async () => "done")()).resolves.not.toThrow();

  // no-mistakes-disable-next-line test-no-nullish-tolerant-assertion -- legacy smoke check
  await expect(invalidate(ids)).resolves.not.toThrow();

  // Near-misses (allowed)
  expect(() => invalidate(ids)).not.toThrow();
  await expect(invalidate(ids)).rejects.toThrow();
  await expect(invalidate(ids)).resolves.toThrow();
  await expect(invalidate(ids)).resolves.toBeUndefined();
  await expect(Promise.resolve(() => work())).resolves.not.toThrow();
  await expect(Promise.resolve(new Error("unexpected"))).resolves.not.toThrow();

  const fn = () => work();
  await expect(Promise.resolve(fn)).resolves.not.toThrow();
  await expect((async () => () => work())()).resolves.not.toThrow();
  await expect(
    (async () => {
      return () => work();
    })(),
  ).resolves.not.toThrow();
}
