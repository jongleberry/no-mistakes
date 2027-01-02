export function retry<T>(task: () => T): T {
  return task();
}
export default { retry: (_task: unknown) => undefined };
