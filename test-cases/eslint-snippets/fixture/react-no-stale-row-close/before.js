import { useState as state } from "react";
export function Grid() {
  const [active, setActive] = state(null);
  async function submit(key) {
    setActive(null);
    await persist(key);
  }
  return submit;
}
