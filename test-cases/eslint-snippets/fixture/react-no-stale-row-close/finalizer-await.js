import { useState as state } from "react";
export function Grid() {
  const [active, setActive] = state(null);
  async function submit(key) {
    try {
      run();
    } finally {
      await persist(key);
    }
    setActive(null);
  }
  return submit;
}
