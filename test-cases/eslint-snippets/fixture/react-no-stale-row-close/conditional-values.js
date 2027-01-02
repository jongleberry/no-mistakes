import { useState as state } from "react";
export function Grid() {
  const [active, setActive] = state(null);
  async function submit(key) {
    const data = ready ? [await persist(key)] : {};
    setActive(null);
  }
  return submit;
}
