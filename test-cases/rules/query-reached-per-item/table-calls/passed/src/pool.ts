export type Task<T> = () => Promise<T>;

export async function withConcurrency<T>(tasks: Task<T>[], limit: number) {
  const results: T[] = [];
  let next = 0;
  async function worker() {
    while (next < tasks.length) {
      const index = next++;
      results[index] = await tasks[index]();
    }
  }
  await Promise.all(Array.from({ length: limit }, worker));
  return results;
}

/** The same loop with one function. */
export async function repeated<T>(task: Task<T>, times: number) {
  for (let turn = 0; turn < times; turn += 1) await task();
}
