import { useState as state } from "react";
export function Grid() {
  const [active, setActive] = state(null);
  async function submit(key) {
    await persist(key);
    setActive((open) => (open === key ? null : open));
  }
  return submit;
}
