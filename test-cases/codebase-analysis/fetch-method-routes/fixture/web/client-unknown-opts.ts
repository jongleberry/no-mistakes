export function sendWidget(options: RequestInit) {
  return fetch("/api/widgets", options);
}
