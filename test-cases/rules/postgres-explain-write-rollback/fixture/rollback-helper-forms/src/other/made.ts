import { a, b, createDb, db, makeHelper, pool, traced, type Helper, type Tx } from "../lib/make";

export const withMade = makeHelper(pool);
export const { withDestructured } = createDb();
export const withTraced = traced("tx", async (fn: (tx: Tx) => Promise<void>) => {
  await fn({ query: async () => ({}) });
});
export const withCast = (async (fn: (tx: Tx) => Promise<void>) => {
  await fn({ query: async () => ({}) });
}) as Helper;
export const withSatisfies = (async (fn: (tx: Tx) => Promise<void>) => {
  await fn({ query: async () => ({}) });
}) satisfies Helper;
export const withMember = db.withRollback;
export const withBound = db.withRollback.bind(db);
export const withCond = process.env.CI ? a : b;
export declare const withDeclared: Helper;
