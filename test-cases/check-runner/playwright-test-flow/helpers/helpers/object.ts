export async function showOrders(orders) {
  await orders.show();
}

export async function showOrdersAt(orders) {
  await orders.showAt('/orders');
}
