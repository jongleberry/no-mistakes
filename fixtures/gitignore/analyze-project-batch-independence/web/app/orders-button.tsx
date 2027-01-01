"use client";
import { useState } from "react";

export function OrdersButton() {
  const [count, setCount] = useState(0);
  const load = async () => {
    const response = await fetch("/api/orders");
    setCount((await response.json()).length);
  };
  void load();
  return <button onClick={load}>{count} orders</button>;
}
