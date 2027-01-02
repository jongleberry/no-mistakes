import { useState as state } from "react";
export function Grid() {
  const [active, setActive] = state(null);
  async function submit(key) {
    const data = { value: await persist(key) };
    setActive(null);
  }
  return submit;
}
