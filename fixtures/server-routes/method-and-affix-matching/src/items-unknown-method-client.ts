export function callItems(method: string) {
  return fetch("/api/items", { method });
}
