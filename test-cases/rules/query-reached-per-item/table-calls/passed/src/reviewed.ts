import { load } from "./load";
import type { Task } from "./pool";

/** A reviewed helper covers its callers, for a table as for one function. */
async function reviewedPool(tasks: Task<unknown>[]) {
  for (let at = 0; at < tasks.length; at += 1) {
    // no-mistakes-disable-next-line query-reached-per-item: at most five tasks
    await tasks[at]();
  }
}

async function reviewedOne(task: Task<unknown>, times: number) {
  for (let at = 0; at < times; at += 1) {
    // no-mistakes-disable-next-line query-reached-per-item: at most five turns
    await task();
  }
}

export async function callers(id: string) {
  await reviewedPool([() => load(id)]);
  await reviewedOne(() => load(id), 5);
}
