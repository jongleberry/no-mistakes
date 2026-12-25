export function listOrders(options: RequestInit) {
  return fetch("/api/orders?page=2", options);
}
