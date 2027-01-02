import { useState as state } from "react";
export function Grid() {
  const [active, setActive] = state(null);
  async function submit(key) {
    await persist(key);
    class Deferred {
      value = setActive(null);
    }
  }
  return submit;
}
