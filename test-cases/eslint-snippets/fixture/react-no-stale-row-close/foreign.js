import { useState as state } from "./local";
export function Grid() {
  const [active, setActive] = state(null);
  async function submit(key) {
    await persist(key);
    setActive(null);
  }
  return submit;
}
