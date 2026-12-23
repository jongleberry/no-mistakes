export function enqueueConfigured(queue: unknown, job: string, options?: unknown) {
  return { queue, job, options };
}
