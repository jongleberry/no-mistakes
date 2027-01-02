import { useState as state } from "react";
export function Grid() {
  const [active, setActive] = state(null);
  async function submit(key) {
    function cancel() {
      setActive(null);
    }
  }
  return submit;
}
