import { query } from "@example/db";
import { limit, track } from "./limits";

const SQL = "SELECT * FROM users WHERE id = $1";

export async function afterAnother(ids: string[], first: Promise<unknown>) {
  return Promise.all([first, ...ids.map((id) => query(SQL, [id]))]); // report
}

export async function alone(ids: string[]) {
  return Promise.all([...ids.map((id) => query(SQL, [id]))]); // report
}

export async function typed(ids: string[], first: Promise<unknown>) {
  return Promise.all([first, ...(ids.map((id) => query(SQL, [id])) as Promise<unknown>[])] as const); // report
}

export async function secondBatch(ids: string[], others: string[]) {
  return Promise.all([...ids.map((id) => track(id)), ...others.map((id) => query(SQL, [id]))]); // report
}

// Two batches in one wait give one finding.
export async function bothBatches(ids: string[], others: string[]) {
  const tasks = ids.map((id) => query(SQL, [id]));
  return Promise.all([...tasks, ...others.map((id) => query(SQL, [id]))]); // report
}

async function runEach(ids: string[], update: (id: string) => Promise<unknown>) {
  await Promise.all([track("start"), ...ids.map((id) => update(id))]);
}

export async function forwarded(ids: string[]) {
  await runEach(ids, (id) => query(SQL, [id])); // report
}

export async function bounded(first: Promise<unknown>) {
  return Promise.all([first, ...["a", "b"].map((id) => query(SQL, [id]))]);
}

export async function chunked(ids: string[], first: Promise<unknown>) {
  return Promise.all([first, ...chunkArray(ids, 10).map((chunk) => query(SQL, chunk))]);
}

export async function limited(ids: string[], first: Promise<unknown>) {
  return Promise.all([first, ...ids.map((id) => limit(() => query(SQL, [id])))]);
}

export async function noQuery(ids: string[], first: Promise<unknown>) {
  return Promise.all([first, ...ids.map((id) => track(id))]);
}

export async function fixedList(id: string) {
  return Promise.all([, query(SQL, [id]), query(SQL, ["1"])]);
}

export async function otherSpread(tasks: Promise<unknown>[], first: Promise<unknown>) {
  return Promise.all([first, ...tasks, ...new Set(tasks)]);
}

export async function inOrder(ids: string[]) {
  return runInOrder([...ids.map((id) => () => query(SQL, [id]))]);
}
