interface FixtureMatchers<T = unknown> {
  not: FixtureMatchers<T>;
  resolves: FixtureMatchers<Awaited<T>>;
  rejects: FixtureMatchers<unknown>;
  toBe(expected: unknown): void;
  toEqual(expected: unknown): void;
  toStrictEqual(expected: unknown): void;
  toBeTruthy(): void;
  toBeFalsy(): void;
  toContain(expected: unknown): void;
  toContainEqual(expected: unknown): void;
  toBeInstanceOf(expected: unknown): void;
  toThrow(expected?: unknown): void;
  toThrowError(expected?: unknown): void;
}

interface FixtureExpect {
  <T>(actual: T): FixtureMatchers<T>;
}

declare const expect: FixtureExpect;

declare module "vitest" {
  export const expect: FixtureExpect;
}

declare module "@jest/globals" {
  export const expect: FixtureExpect;
}
