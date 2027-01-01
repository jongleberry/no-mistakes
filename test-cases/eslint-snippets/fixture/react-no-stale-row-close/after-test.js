import { useState as state } from "react";
export function Grid() {
  const [active, setActive] = state(null);
  async function submit(key) {
    if (!(await persist(key))) return;
    setActive(null);
  }
  return submit;
}
