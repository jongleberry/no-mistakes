import { query } from "@example/db";
import { limit, track } from "./limits";

const SQL = "SELECT * FROM users WHERE id = $1";

export async function direct(ids: string[]) {
  return Promise.all(ids.map((id) => query(SQL, [id]))); // report
}

export async function stored(ids: string[]) {
  const tasks = ids.map((id) => query(SQL, [id]));
  return Promise.all(tasks); // report
}

export async function storedAsync(ids: string[]) {
  const tasks = ids.map(async (id) => {
    const rows = await query(SQL, [id]);
    return rows[0];
  });
  track(tasks.length);
  return await Promise.all(tasks); // report
}

export async function storedReference(ids: string[]) {
  const load = (id: string) => query(SQL, [id]);
  const tasks = ids.map(load);
  return Promise.all(tasks); // report
}

export async function typed(ids: string[]) {
  const tasks = ids.map((id) => query(SQL, [id])) as Promise<unknown>[];
  return Promise.all(tasks!); // report
}

export async function spread(ids: string[], first: Promise<unknown>) {
  const tasks = ids.map((id) => query(SQL, [id]));
  return Promise.all([first, ...tasks]); // report
}

export async function twoBatches(ids: string[]) {
  const tasks = ids.map((id) => query(SQL, [id]));
  const others = ids.map((id) => track(id));
  return Promise.all([...tasks, ...others]); // report
}

// A stored and a spread batch in one wait give one finding.
export async function bothBatches(ids: string[], others: string[]) {
  const tasks = ids.map((id) => query(SQL, [id]));
  return Promise.all([...tasks, ...others.map((id) => query(SQL, [id]))]); // report
}

export async function invoked(ids: string[]) {
  const tasks = ids.map((id) => (async () => query(SQL, [id]))());
  return Promise.all(tasks); // report
}

export async function changedAfter(ids: string[]) {
  const tasks = ids.map((id) => query(SQL, [id]));
  const rows = await Promise.all(tasks); // report
  tasks.length = 0;
  return rows;
}

async function runEach(ids: string[], update: (id: string) => Promise<unknown>) {
  const tasks = ids.map((id) => update(id));
  await Promise.all(tasks);
}

export async function forwarded(ids: string[]) {
  await runEach(ids, (id) => query(SQL, [id])); // report
}

export async function forwardedLimited(ids: string[]) {
  await runEach(ids, (id) => limit(() => query(SQL, [id])));
}

export async function forwardedBounded() {
  await runEach(["a", "b"], (id) => query(SQL, [id]));
}

export async function bounded() {
  const tasks = ["a", "b"].map((id) => query(SQL, [id]));
  return Promise.all(tasks);
}

export async function chunked(ids: string[]) {
  for (const chunk of chunkArray(ids, 10)) {
    const tasks = chunk.map((id) => query(SQL, [id]));
    await Promise.all(tasks);
  }
}

export async function inTurn(ids: string[]) {
  for (const id of ids) await query(SQL, [id]);
}

export async function noQuery(ids: string[]) {
  const tasks = ids.map((id) => track(id));
  return Promise.all(tasks);
}

export async function limitedInside(ids: string[]) {
  const tasks = ids.map((id) => limit(() => query(SQL, [id])));
  return Promise.all(tasks);
}

export async function limitedReference(ids: string[]) {
  const load = (id: string) => limit(() => query(SQL, [id]));
  const tasks = ids.map(load);
  return Promise.all(tasks);
}

export async function limitedOutside(ids: string[]) {
  const tasks = limit(ids.map((id) => () => query(SQL, [id])));
  return Promise.all(tasks);
}

export async function limitedAtTheWait(ids: string[]) {
  const tasks = ids.map((id) => () => query(SQL, [id]));
  return Promise.all(limit(tasks));
}

export async function replaced(ids: string[]) {
  let tasks = ids.map((id) => query(SQL, [id]));
  tasks = [];
  return Promise.all(tasks);
}

export async function reassignable(ids: string[]) {
  let tasks = ids.map((id) => query(SQL, [id]));
  return Promise.all(tasks);
}

export async function grown(ids: string[], first: Promise<unknown>) {
  const tasks = ids.map((id) => query(SQL, [id]));
  tasks.push(first);
  return Promise.all(tasks);
}

export async function grownInCallback(ids: string[], others: Promise<unknown>[]) {
  const tasks = ids.map((id) => query(SQL, [id]));
  others.forEach((other) => tasks.push(other));
  return Promise.all(tasks);
}

export async function shortened(ids: string[]) {
  const tasks = ids.map((id) => query(SQL, [id]));
  tasks.length = 5;
  return Promise.all(tasks);
}

export async function itemReplaced(ids: string[], first: Promise<unknown>) {
  const tasks = ids.map((id) => query(SQL, [id]));
  tasks[0] = first;
  return Promise.all(tasks);
}

export async function itemDeleted(ids: string[]) {
  const tasks = ids.map((id) => query(SQL, [id]));
  delete tasks[0];
  return Promise.all(tasks);
}

export function laterCallback(ids: string[]) {
  const tasks = ids.map((id) => query(SQL, [id]));
  return () => Promise.all(tasks);
}

export async function otherVariable(ids: string[], jobs: Promise<unknown>[]) {
  const tasks = ids.map((id) => track(id));
  await Promise.all(jobs);
  return tasks;
}

export async function suppressed(ids: string[]) {
  const tasks = ids.map((id) => query(SQL, [id]));
  // no-mistakes-disable-next-line postgres-no-unbounded-query-fanout -- the API caps ids at five
  return Promise.all(tasks);
}
