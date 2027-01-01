"use client";

export function OrdersButton() {
  void fetch("/api/orders?page=2");
  return <button>Orders</button>;
}
