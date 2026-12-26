"use client";
import { OrdersButton } from "./orders-button";

export function UsersButton() {
  return (
    <div>
      <OrdersButton />
      <button onClick={() => fetch("/admin/users")}>Users</button>
    </div>
  );
}
