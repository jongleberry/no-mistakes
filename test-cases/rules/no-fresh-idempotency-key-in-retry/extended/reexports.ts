import type { Foo } from "./types";
import { nextId } from "./ids";
import { retry } from "./retry";

export type { Foo };
export * from "./retry";
export * as retryNs from "./retry";
export { retry as retryAlias } from "./retry";
export { type Bar } from "./types";

declare function createItem(input: Record<string, unknown>): Promise<void>;

export const makeKey = () => crypto.randomUUID();
export const makeAlias = makeKey;
export { makeKey as exportedMakeKey };
export const makeFnExpr = function () {
  return crypto.randomUUID();
};
export const globalAlias = globalThis.crypto.randomUUID;
export const nextIdAlias = nextId;

export default function defaultHandler() {
  return createItem({ idempotencyKey: crypto.randomUUID() });
}
export { retry };
