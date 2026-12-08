import { expect } from "vitest";

declare const bannedUser: { id: string };
declare const result: { sourceUserId: string | null | undefined };
declare const x: unknown;

// no-mistakes-disable-next-line test-no-nullish-tolerant-assertion -- legacy nullable membership
expect([bannedUser.id, null]).toContain(result.sourceUserId);

expect(x === undefined || typeof x === "object").toBe(true); // no-mistakes-disable-line test-no-nullish-tolerant-assertion -- legacy nullable disjunction

// no-mistakes-disable-next-line test-no-nullish-tolerant-assertion
expect([bannedUser.id, null]).toContain(result.sourceUserId);

// no-mistakes-disable-next-line test-no-nullish-tolerant-assertion --
expect(x === undefined || typeof x === "object").toBe(true);

// Async modifiers are outside syntactic nullish-tolerant checks.
void expect(Promise.resolve([bannedUser.id, null])).resolves.toContain(result.sourceUserId);
void expect(Promise.resolve(x === undefined || typeof x === "object")).resolves.toBe(true);
void expect(Promise.reject([bannedUser.id, null])).rejects.toContain(result.sourceUserId);
