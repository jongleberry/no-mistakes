import { read } from "@example/db";
import sql from "sql-template-strings";

// Two tests here can see different values: another loop pass, callback run or
// helper call. `FOR` and `UPDATE` only form a lock when they come out
// differently, so each site keeps its lock or is reported.
declare function pick(i: unknown): string | null | undefined;

export async function forPasses() {
  const query = sql`SELECT id FROM for_passes`;
  for (let i = 0; i < 2; i++) {
    const x = pick(i);
    if (x) query.append(sql` FOR`);
    if (!x) query.append(sql` UPDATE`);
  }
  await read(query);
}

export async function forOfPasses(ids: (string | undefined)[]) {
  const query = sql`SELECT id FROM for_of_passes`;
  for (const id of ids) {
    if (id !== undefined) query.append(sql` FOR`);
    if (id === undefined) query.append(sql` UPDATE`);
  }
  await read(query);
}

export async function whilePasses() {
  const query = sql`SELECT id FROM while_passes`;
  let i = 0;
  while (i < 2) {
    const x = pick(i++);
    if (x != null) query.append(sql` FOR`);
    if (x == null) query.append(sql` UPDATE`);
  }
  await read(query);
}

export async function entriesPasses(ids: string[]) {
  const query = sql`SELECT id FROM entries_passes`;
  for (const [, id] of ids.entries()) {
    if (id) query.append(sql` FOR`);
    if (!id) query.append(sql` UPDATE`);
  }
  await read(query);
}

export async function forEachRuns(ids: string[]) {
  const query = sql`SELECT id FROM for_each_runs`;
  ids.forEach((id) => {
    query.append(id ? sql` FOR` : sql` UPDATE`);
  });
  await read(query);
}

export async function mapRuns(ids: string[]) {
  const query = sql`SELECT id FROM map_runs`;
  ids.map((id) => query.append(id ? sql` FOR` : sql` UPDATE`));
  await read(query);
}

export async function joinRuns(ids: string[]) {
  const query = sql`SELECT id FROM join_runs`;
  query.append(ids.map((id) => (id ? " FOR" : " UPDATE")).join(""));
  await read(query);
}

function declared(p: string | undefined, first: boolean) {
  return p ? (first ? " FOR" : "") : first ? "" : " UPDATE";
}

const arrow = (p: string | undefined, first: boolean) =>
  p ? (first ? " FOR" : "") : first ? "" : " UPDATE";

function recursive(p: string | undefined, first: boolean, depth: number): string {
  if (depth > 0) return recursive(p, first, depth - 1);
  return p ? (first ? " FOR" : "") : first ? "" : " UPDATE";
}

export async function declaredCalls(a?: string, b?: string) {
  await read(`SELECT id FROM declared_calls${declared(a, true)}${declared(b, false)}`);
}

export async function arrowCalls(a?: string, b?: string) {
  await read(`SELECT id FROM arrow_calls${arrow(a, true)}${arrow(b, false)}`);
}

export async function recursiveCalls(a?: string, b?: string) {
  await read(`SELECT id FROM recursive_calls${recursive(a, true, 1)}${recursive(b, false, 1)}`);
}

export async function appendingCalls(a?: string, b?: string) {
  const query = sql`SELECT id FROM appending_calls`;
  const add = (p: string | undefined, first: boolean) => {
    if (p) if (first) query.append(sql` FOR`);
    if (!p) if (!first) query.append(sql` UPDATE`);
  };
  add(a, true);
  add(b, false);
  await read(query);
}

function built(p: string | undefined, first: boolean) {
  const part = sql``;
  if (p) if (first) part.append(sql` FOR`);
  if (!p) if (!first) part.append(sql` UPDATE`);
  return part;
}

export async function builtCalls(a?: string, b?: string) {
  const query = sql`SELECT id FROM built_calls`;
  query.append(built(a, true));
  query.append(built(b, false));
  await read(query);
}
