// Copies and objects built in a helper of this file: each exported function takes
// the lock that its helper runs, and no object leaves a gap.
import { beginTransaction } from "@example/db";

async function joinCopy(options: any) {
  const next = { ...options, notify: false };
  await beginTransaction(next, async (inner: any) => {
    await inner("SELECT id FROM items WHERE name = 'copy' FOR UPDATE");
  });
}

export async function throughLibrary() {
  await using tx = await beginTransaction();
  await joinCopy({ query: tx });
}

async function lockInner(input: { query?: any; queryOptions: any }) {
  await input.queryOptions.query("SELECT id FROM items WHERE name = 'inner' FOR UPDATE");
}

async function buildInner(query: any) {
  const options = { query };
  const input = { query, queryOptions: options };
  await lockInner(input);
}

export async function throughInner() {
  await using tx = await beginTransaction();
  await buildInner(tx);
}
