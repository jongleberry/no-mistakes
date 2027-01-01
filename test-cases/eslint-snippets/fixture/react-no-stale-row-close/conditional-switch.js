import { useState as state } from "react";
export function Grid() {
  const [active, setActive] = state(null);
  async function submit(key) {
    switch (ready) {
      case true:
        await persist(key);
        break;
    }
    setActive(null);
  }
  return submit;
}
