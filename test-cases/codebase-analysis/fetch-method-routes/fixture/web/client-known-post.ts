export function createWidget() {
  return fetch("/api/widgets", { method: "post" });
}
