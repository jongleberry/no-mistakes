import type { Tx } from "../lib/make";

export async function withDbTx(fn: (tx: Tx) => Promise<void>) {
  await fn({ query: async () => ({}) });
}
