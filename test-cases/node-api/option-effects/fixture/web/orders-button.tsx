"use client";

export function OrdersButton() {
  return <button onClick={() => fetch("/api/orders?page=2")}>Orders</button>;
}
