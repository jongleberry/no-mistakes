import { useState as state } from "react";
export function Grid() {
  const [active, setActive] = state(null);
  async function submit(key) {
    switch (await persist(key)) {
      case 1:
        setActive(null);
        break;
    }
    setActive(null);
  }
  return submit;
}
