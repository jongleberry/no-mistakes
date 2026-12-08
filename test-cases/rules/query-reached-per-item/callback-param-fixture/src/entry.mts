import { sql, write } from './db.mjs';

interface Row {
  id: string;
}

declare const rows: Row[];
declare function log(id: string): Promise<void>;

async function runBatch(items: Row[], updateFn: (id: string) => Promise<void>) {
  await Promise.all(items.map((row) => updateFn(row.id)));
}

async function runOuter(items: Row[], fn: (id: string) => Promise<void>) {
  await runBatch(items, fn);
}

const stored: ((id: string) => Promise<void>)[] = [];
function storeCallback(items: Row[], fn: (id: string) => Promise<void>) {
  stored.push(fn);
  return items.length;
}

async function updateRow(id: string) {
  await write(sql`UPDATE t SET seen = true WHERE id = ${id}`);
}

export async function runClean() {
  await runBatch(rows, (id) => log(id));
  storeCallback(rows, (id) => write(sql`UPDATE t SET stored = true WHERE id = ${id}`));
}

export async function runDirtyInline() {
  await runBatch(rows, (id) => write(sql`UPDATE t SET seen = true WHERE id = ${id}`));
}

export async function runDirtyDirect() {
  await runBatch(rows, write);
}

export async function runDirtyNamedHelper() {
  await runBatch(rows, updateRow);
}

export async function runDirtyTransitive() {
  await runOuter(rows, (id) => write(sql`UPDATE t SET outer_seen = true WHERE id = ${id}`));
}

export async function runSuppressed() {
  // no-mistakes-disable-next-line query-reached-per-item: intentional per-item callback
  await runBatch(rows, (id) => write(sql`UPDATE t SET suppressed = true WHERE id = ${id}`));
}

function makeRunner(items: Row[], fn: (id: string) => Promise<void>) {
  return () => {
    for (const row of items) {
      void fn(row.id);
    }
  };
}

export function runReturnedClosure() {
  void makeRunner(rows, log);
  return makeRunner(rows, write);
}
