export function enqueueConfigured(queue: unknown, job: string, options?: unknown) {
  return { queue, job, options };
}

export function makeReturnedEnqueue(queue: unknown, job: string) {
  return (data: unknown, options?: unknown) => ({ queue, job, data, options });
}
