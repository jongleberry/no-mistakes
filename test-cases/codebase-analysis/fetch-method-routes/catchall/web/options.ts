export function listOrders(options: RequestInit) {
  fetch("/api/orders?page=2", options);
  return fetch("/api/orders?sort=asc", options);
}

export function listPlainOrders() {
  return fetch("/api/orders?page=2");
}
