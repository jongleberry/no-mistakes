import { expect } from "vitest";

declare function getStripeClient(): object;
declare function otherClient(): object;
declare function getItem(index: number): string;
declare function getConfig(env: string | undefined, version: number): object;
declare function getBucket(id: bigint): object;
declare function fetchToken(): Promise<string>;
declare function nextSeq(value: number): number;
declare const stripe: { getClient(region: string): object };
declare const regionA: string;
declare const regionB: string;
declare const expectedClient: object;

export async function sameCallCases() {
  // Positive cases (same-call, advisory)
  expect(getStripeClient()).toBe(getStripeClient());
  expect(getStripeClient()).toEqual(getStripeClient());
  expect(getStripeClient()).toStrictEqual(getStripeClient());
  expect(stripe.getClient(regionA)).toBe(stripe.getClient(regionA));
  expect(getConfig("prod", 1)).toEqual(getConfig("prod", 1));
  expect(getConfig(`prod`, 1)).toEqual(getConfig("prod", 1));
  expect(getBucket(-1n)).toBe(getBucket(-1n));
  expect(await fetchToken()).toBe(await fetchToken());
  expect(getConfig(undefined, -1)).toBe(getConfig(undefined, -1));
  expect(getConfig(void 0, -1)).toBe(getConfig(void 0, -1));

  // no-mistakes-disable-next-line test-no-unfailable-assertion -- verifies singleton memoization
  expect(getStripeClient()).toBe(getStripeClient());

  // Near-misses (allowed)
  expect(getItem(0)).toBe(getItem(1));
  expect(getItem(-0)).toBe(getItem(0));
  expect(stripe.getClient(regionA)).toBe(stripe.getClient(regionB));
  expect(getStripeClient()).not.toBe(getStripeClient());
  expect(getStripeClient()).toBe(otherClient());
  expect(getStripeClient()).toBe(expectedClient);

  let seq = 0;
  expect(nextSeq(seq++)).toBe(nextSeq(seq++));
  expect(nextSeq(void seq++)).toBe(nextSeq(void seq++));
  expect(await fetchToken()).toBe(fetchToken() as unknown as string);
}
