import { useState as state } from "react";
export function Grid() {
  const [active, setActive] = state(null);
  async function submit(key) {
    const data = (await persist(key)).data;
    setActive(null);
  }
  return submit;
}
