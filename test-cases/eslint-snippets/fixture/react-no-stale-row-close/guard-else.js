import { useState as state } from "react";
export function Grid() {
  const [active, setActive] = state(null);
  async function submit(key) {
    if (await persist(key)) return;
    else setActive(null);
  }
  return submit;
}
