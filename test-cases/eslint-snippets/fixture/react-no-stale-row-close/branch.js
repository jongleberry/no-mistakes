import { useState as state } from "react";
export function Grid() {
  const [active, setActive] = state(null);
  async function submit(key) {
    if (busy) {
      await persist(key);
    } else setActive(null);
  }
  return submit;
}
