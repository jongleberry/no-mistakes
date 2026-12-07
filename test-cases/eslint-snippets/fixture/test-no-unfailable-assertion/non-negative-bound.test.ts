import { expect } from "vitest";

declare const result: {
  matches: string[];
  count: number;
};
declare const optionalResult: { matches: string[]; getMatches: () => string[] } | undefined;
declare const maybeMatches: { matches?: string[] };
declare const items: Set<string>;
declare const balance: number;
declare const minCount: number;
declare const asyncMatches: Promise<number>;

// Positive cases (non-negative-bound)
expect(result.matches.length).toBeGreaterThanOrEqual(0);
expect(items.size).toBeGreaterThanOrEqual(0);
expect(result.matches.length).toBeGreaterThan(-1);
expect(result.matches.length).toBeGreaterThan(-1n);
expect(result.matches.length).not.toBeLessThan(0);
expect(result.matches.length).not.toBeLessThanOrEqual(-1);
expect(result.matches.length).toBeGreaterThanOrEqual(-0);

const zero = 0;
expect(result.matches.length).toBeGreaterThanOrEqual(zero);

const matchCount = result.matches.length;
expect(matchCount).toBeGreaterThanOrEqual(0);

// no-mistakes-disable-next-line test-no-unfailable-assertion -- legacy contract check
expect(result.matches.length).toBeGreaterThanOrEqual(0);

// Near-misses (allowed)
expect(result.matches.length).toBeGreaterThanOrEqual(1);
expect(result.matches.length).toBeGreaterThan(0);
expect(result.matches.length).not.toBeLessThan(1);
expect(result.matches.length).not.toBeLessThanOrEqual(0);
expect(maybeMatches.matches?.length).toBeGreaterThanOrEqual(0);
expect(optionalResult?.matches.length).toBeGreaterThanOrEqual(0);
expect((optionalResult?.matches).length).toBeGreaterThanOrEqual(0);
expect(optionalResult?.getMatches().length).toBeGreaterThanOrEqual(0);
expect(balance).toBeGreaterThanOrEqual(0);
expect(result.count).toBeGreaterThanOrEqual(0);
expect(result.matches.length).toBeGreaterThanOrEqual(minCount);
expect(result.matches.length).not.toBeGreaterThanOrEqual(0);
expect(result.matches.length).toBeLessThan(0);
await expect(asyncMatches).resolves.toBeGreaterThanOrEqual(0);
