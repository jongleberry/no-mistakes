export function updateWidget(extra: RequestInit) {
  return fetch("/api/widgets", { method: "PUT", ...extra });
}
