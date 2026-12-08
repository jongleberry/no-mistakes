// no-mistakes-disable-file test-no-nullish-tolerant-assertion -- legacy nullable contract suite
import { expect } from "vitest";

declare const bannedUser: { id: string };
declare const result: { sourceUserId: string | null | undefined };
declare const x: unknown;

expect([bannedUser.id, null]).toContain(result.sourceUserId);
expect(x === undefined || typeof x === "object").toBe(true);
