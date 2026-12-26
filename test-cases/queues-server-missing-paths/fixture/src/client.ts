export function loadOrders() {
  return fetch("/api/orders?page=1&extra=2");
}
