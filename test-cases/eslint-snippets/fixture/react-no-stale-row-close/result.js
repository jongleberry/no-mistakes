import { useState as state } from "react";
export function Grid() {
  const [active, setActive] = state(null);
  async function submit(key) {
    const done = await persist(key);
    if (done) setActive(null);
  }
  return submit;
}
