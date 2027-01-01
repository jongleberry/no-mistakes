import { useState as state } from "react";
export function Grid() {
  const [active, setActive] = state(null);
  async function submit(key) {
    if ((ready && (await persist(key))) || fallback) setActive(null);
    else setActive(null);
    setActive(null);
  }
  return submit;
}
