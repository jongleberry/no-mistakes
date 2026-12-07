interface FixtureMatchers<T = unknown> {
  not: FixtureMatchers<T>;
  toBeDefined(): void;
  toBeUndefined(): void;
  toBeTruthy(): void;
  toBeFalsy(): void;
  toBeNull(): void;
  toBe(expected: unknown): void;
  toBeInTheDocument(): void;
}

declare module "vitest" {
  export function describe(name: string, fn: () => void): void;
  export function it(name: string, fn: () => void): void;
  export function expect<T>(actual: T): FixtureMatchers<T>;
}

declare module "@testing-library/react" {
  export interface Queries {
    getByText(text: string): HTMLElement;
    getByRole(role: string): HTMLElement;
  }
  export const screen: Queries;
}

declare module "@testing-library/jest-dom/vitest" {}
