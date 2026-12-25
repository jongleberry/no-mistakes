export function makeReturnedEnqueue(queue: unknown, job: string) {
  return (_payload: unknown, _options?: Record<string, unknown>) => ({
    queue,
    job,
  });
}
