export function createWorker(
  _queue: string,
  _processor: (job: { name: string }) => Promise<unknown>,
) {
  return {};
}
