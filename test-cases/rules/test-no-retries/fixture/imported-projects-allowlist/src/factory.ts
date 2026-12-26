export function buildEntry(name: string) {
  return { test: { name, retry: 0 } };
}
export function getRetry() {
  return 0;
}
