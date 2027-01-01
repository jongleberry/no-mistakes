import { useState as state } from "react";
export function Grid() {
  const [active, setActive] = state(null);
  async function submit(key) {
    try {
      await persist(key);
    } catch {
      setActive(null);
    }
    setActive(null);
  }
  return submit;
}
