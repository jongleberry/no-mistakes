export async function loadOrders() {
  return fetch("/api/orders?limit=5");
}
