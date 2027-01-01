import { useState as state } from "react";
export function Grid(state) {
  const [active, setActive] = state(null);
  async function submit(key) {
    await persist(key);
    setActive(null);
  }
  return submit;
}
