import { load, trim } from "./load";
import { repeated, withConcurrency, type Task } from "./pool";

export async function loadEach(ids: string[]) {
  return withConcurrency(ids.map((id) => () => load(id)), 5); // finding
}

export async function trimEach(ids: string[]) {
  return withConcurrency(ids.map((id) => () => trim(id)), 5);
}

export async function loadPushed(ids: string[]) {
  const tasks: Task<unknown>[] = [];
  for (const id of ids) tasks.push(() => load(id));
  return withConcurrency(tasks.slice(1), 5); // finding
}

export async function trimPushed(ids: string[]) {
  const tasks: Task<string>[] = [];
  for (const id of ids) tasks.push(() => trim(id));
  return withConcurrency(tasks, 5);
}

export async function loadListed(id: string) {
  await withConcurrency([() => trim(id), () => load(id)], 2); // finding
  await withConcurrency([() => trim(id), async () => id], 2);
}

function trimTask(id: string) {
  return () => trim(id);
}

export async function namedMapper(ids: string[]) {
  return withConcurrency(ids.map(trimTask), 5);
}

/** Helpers that only pass the table on are judged where it is made. */
async function inFives<T>(tasks: Task<T>[]) {
  return withConcurrency(tasks, 5);
}

export async function throughHelper(ids: string[]) {
  await inFives(ids.map((id) => () => load(id))); // finding
  await inFives(ids.map((id) => () => trim(id)));
}

export async function single(id: string) {
  await repeated(() => load(id), 5); // finding
  await repeated(() => trim(id), 5);
}
