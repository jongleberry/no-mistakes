import { useState as state } from "react";
export function Grid() {
  const [active, setActive] = state(null);
  async function submit(key) {
    await persist(key);
    if (ok) {
      setActive(null);
    }
  }
  return submit;
}
