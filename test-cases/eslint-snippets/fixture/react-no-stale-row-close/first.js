import { useState as state } from "react";
export function Grid() {
  const [setActive, active] = state(null);
  async function submit(key) {
    await persist(key);
    setActive(null);
  }
  return submit;
}
