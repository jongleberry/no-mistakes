import { load } from "./load";

type Row = { at: number; id: string };
type Bucket = { rows: Row[]; seen: Set<string>; total: number };

declare function makeBuckets(): Bucket[];

export async function fillPlain(buckets: Bucket[], rows: Row[]) {
  for (const row of rows) {
    buckets[row.at]!.seen.add(row.id);
    buckets[row.at]!.rows.push(row);
  }
}

export async function fillCount(buckets: Bucket[], rows: Row[]) {
  for (const row of rows) {
    buckets[row.at]!.seen.add(row.id);
    buckets[row.at]!.rows.push(row);
    buckets[row.at]!.total += 1;
  }
}

export async function fillRecurse(buckets: Bucket[], rows: Row[], more: Row[]) {
  for (const row of rows) {
    buckets[row.at]!.seen.add(row.id);
    buckets[row.at]!.rows.push(row);
  }
  if (more.length > 0) {
    await fillRecurse(buckets, more, []);
  }
}

export async function fillCountRecurse(buckets: Bucket[], rows: Row[], more: Row[]) {
  for (const row of rows) {
    buckets[row.at]!.seen.add(row.id);
    buckets[row.at]!.rows.push(row);
    buckets[row.at]!.total += 1;
  }
  if (more.length > 0) {
    await fillCountRecurse(buckets, more, []);
  }
}

export async function fillWithReplace(buckets: Bucket[], rows: Row[]) {
  for (const row of rows) {
    buckets[row.at] ??= { rows: [], seen: new Set(), total: 0 };
    buckets[row.at]!.seen.add(row.id);
    buckets[row.at]!.rows.push(row);
  }
}

export async function callBuckets(rows: Row[]) {
  const clean: Bucket[] = [{ rows: [], seen: new Set(), total: 0 }];
  await fillPlain(clean, rows);
  await fillCount(clean, rows);
  await fillRecurse(clean, rows, []);
  await fillCountRecurse(clean, rows, []);
  await fillWithReplace(clean, rows);
  await fillCount(makeBuckets(), rows);
  await fillCount([{ rows: [], seen: { add: load } as unknown as Set<string>, total: 0 }], rows); // finding
}
