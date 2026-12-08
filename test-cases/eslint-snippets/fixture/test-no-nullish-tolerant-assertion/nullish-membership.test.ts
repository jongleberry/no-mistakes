import { expect } from "vitest";

declare const bannedUser: { id: string };
declare const otherUser: { id: string };
declare const result: { sourceUserId: string | null | undefined };
declare const allowedIds: Array<string | null>;
declare const extraIds: string[];
declare const first: { name: string | null };
declare const second: { name: string | null };
declare const count: number;

// Positive cases (nullish-membership)
expect([bannedUser.id, null]).toContain(result.sourceUserId);
expect([bannedUser.id, undefined]).toContain(result.sourceUserId);
expect([bannedUser.id, void 0]).toContainEqual(result.sourceUserId);

const missing = null;
expect([bannedUser.id, missing]).toContain(result.sourceUserId);

const allowedOutcomes = [bannedUser.id, null];
expect(allowedOutcomes).toContain(result.sourceUserId);
expect([bannedUser.id, null]).toContain(null);

// no-mistakes-disable-next-line test-no-nullish-tolerant-assertion -- transition allows null sourceUserId
expect([bannedUser.id, null]).toContain(result.sourceUserId);

// Near-misses (allowed)
expect([bannedUser.id, otherUser.id]).toContain(result.sourceUserId);
expect([bannedUser.id, ""]).toContain(result.sourceUserId);
expect([0, 1]).toContain(count);
expect([null, undefined]).toContain(result.sourceUserId);
expect([null]).toContain(result.sourceUserId);
expect([bannedUser.id, null]).not.toContain(result.sourceUserId);
expect(allowedIds).toContain(null);
expect(allowedIds).toContain(result.sourceUserId);
expect([null, bannedUser.id, ...extraIds]).toContain(result.sourceUserId);

const mutatedAllowed: Array<string | null> = [null, bannedUser.id];
mutatedAllowed.shift();
expect(mutatedAllowed).toContain(result.sourceUserId);
expect([first.name, second.name, null]).toContain("alice");

const expectedName = "alice";
expect([first.name, second.name, null]).toContain(expectedName);
expect([first.name, second.name, null]).toContain(-1);
expect([first.name, second.name, null]).toContain({ name: "alice" });
expect([first.name, second.name, null]).toContain(undefined);
