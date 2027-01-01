"use client";
import { OrdersButton } from "./orders-button";

export function UsersButton() {
  void fetch("/admin/users");
  return (
    <div>
      <OrdersButton />
      <button>Users</button>
    </div>
  );
}
