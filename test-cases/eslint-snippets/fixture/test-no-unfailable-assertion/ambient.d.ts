interface FixtureMatchers<T = unknown> {
  not: FixtureMatchers<T>;
  resolves: FixtureMatchers<Awaited<T>>;
  rejects: FixtureMatchers<unknown>;
  toBeDefined(): void;
  toBeUndefined(): void;
  toBeTruthy(): void;
  toBeFalsy(): void;
  toBeNull(): void;
  toBeNaN(): void;
  toBeCloseTo(expected: number, digits?: number): void;
  toHaveLength(expected: number): void;
  toMatch(expected: string | RegExp): void;
  toBe(expected: unknown): void;
  toEqual(expected: unknown): void;
  toStrictEqual(expected: unknown): void;
  toBeGreaterThan(expected: number | bigint): void;
  toBeGreaterThanOrEqual(expected: number | bigint): void;
  toBeLessThan(expected: number | bigint): void;
  toBeLessThanOrEqual(expected: number | bigint): void;
  toContain(expected: unknown): void;
  toContainEqual(expected: unknown): void;
  toHaveTextContent(expected: string): void;
  toBeInTheDocument(): void;
  toBeEmptyDOMElement(): void;
  toBeVisible(): Promise<void>;
  toMatchFileSnapshot(path: string): Promise<void>;
  toBeTypeOf(expected: string): void;
  toBeInstanceOf(expected: unknown): void;
  toThrow(expected?: unknown): void;
  toThrowError(expected?: unknown): void;
}

interface FixtureExpect {
  <T>(actual: T): FixtureMatchers<T>;
  soft<T>(actual: T): FixtureMatchers<T>;
  poll<T>(fn: () => T): FixtureMatchers<T>;
  assertions(count: number): void;
  hasAssertions(): void;
}

declare const expect: FixtureExpect;

declare module "vitest" {
  export const expect: FixtureExpect;
}

declare module "@jest/globals" {
  export const expect: FixtureExpect;
}

declare module "@testing-library/react" {
  export interface Queries {
    container: HTMLElement;
    getByText(text: string): HTMLElement;
    getAllByRole(role: string): HTMLElement[];
    getByRole(role: string): HTMLElement;
    getByLabelText(text: string): HTMLElement;
    findByText(text: string): Promise<HTMLElement>;
    findAllByRole(role: string): Promise<HTMLElement[]>;
    queryByText(text: string): HTMLElement | null;
    queryAllByText(text: string): HTMLElement[];
  }
  export const screen: Queries;
  export function render(
    ui: unknown,
    options?: { container?: HTMLElement; baseElement?: HTMLElement; hydrate?: boolean },
  ): Queries;
  export function within(element: HTMLElement): Queries;
  export function within<Q extends Record<string, (...args: never[]) => unknown>>(
    element: HTMLElement,
    queries: Q,
  ): Queries & { [K in keyof Q]: (...args: never[]) => ReturnType<Q[K]> };
}

declare module "@testing-library/dom" {
  export function getByText(container: HTMLElement, text: string): HTMLElement;
}

declare module "@testing-library/jest-dom/vitest" {}
declare module "@testing-library/jest-dom" {}
declare module "@testing-library/jest-dom/matchers" {
  export const toBeVisible: unknown;
}

declare module "@playwright/test" {
  export interface Locator {
    locator(selector: string): Locator;
    getByTestId(testId: string): Locator;
    getByRole(role: string): Locator;
    getByText(text: string): Locator;
    first(): Locator;
    filter(options: { hasText?: string }): Locator;
    click(): Promise<void>;
  }
  export interface FrameLocator {
    locator(selector: string): Locator;
    getByRole(role: string): Locator;
  }
  export interface Frame {
    locator(selector: string): Locator;
    getByText(text: string): Locator;
  }
  export interface Page {
    locator(selector: string): Locator;
    getByTestId(testId: string): Locator;
    getByRole(role: string): Locator;
    frameLocator(selector: string): FrameLocator;
  }
  export const expect: FixtureExpect;
}
