export interface Tx {
  query(sql: string): Promise<unknown>;
}

export type Helper = (fn: (tx: Tx) => Promise<void>) => Promise<void>;

export const pool = {};

export function makeHelper(_pool: unknown): Helper {
  return async (fn) => {
    await fn({ query: async () => ({}) });
  };
}

export function createDb(): { withDestructured: Helper } {
  return { withDestructured: makeHelper(pool) };
}

export function traced(_name: string, helper: Helper): Helper {
  return helper;
}

export const db = {
  withRollback: makeHelper(pool),
};

export const a: Helper = makeHelper(pool);
export const b: Helper = makeHelper(pool);
