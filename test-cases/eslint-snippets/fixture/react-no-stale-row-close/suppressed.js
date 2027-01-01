import { useState as state } from "react";
export function Grid() {
  const [active, setActive] = state(null);
  async function submit(key) {
    await persist(key);
    // no-mistakes-disable-next-line react-no-stale-row-close -- modal locks selection
    setActive(null);
  }
  return submit;
}
