import { useState as state } from "react";
export function Grid() {
  const [active, setActive] = state(null);
  async function submit(key) {
    async function other() {
      await persist(key);
    }
    setActive(null);
  }
  return submit;
}
