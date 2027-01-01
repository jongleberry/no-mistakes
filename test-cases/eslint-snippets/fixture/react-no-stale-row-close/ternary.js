import { useState as state } from "react";
export function Grid() {
  const [active, setActive] = state(null);
  async function submit(key) {
    const data = (await persist(key)) ? yes : no;
    setActive(null);
  }
  return submit;
}
