import { useState as state } from "react";
export function Grid() {
  const [active, setActive] = state(null);
  async function submit(key) {
    try {
      run();
    } catch {
      await persist(key);
    } finally {
      setActive(null);
    }
    setActive(null);
  }
  return submit;
}
