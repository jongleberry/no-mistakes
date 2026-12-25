import type { Tx } from "../lib/make";

export async function withPlain(fn: (tx: Tx) => Promise<void>) {
  await fn({ query: async () => ({}) });
}
