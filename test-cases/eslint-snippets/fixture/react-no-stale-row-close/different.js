import { useState as state } from "react";
export function Grid() {
  const [active, setDraft] = state(null);
  async function submit(key) {
    await persist(key);
    setDraft(null);
  }
  return submit;
}
