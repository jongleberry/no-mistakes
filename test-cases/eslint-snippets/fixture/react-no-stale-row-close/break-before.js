import { useState } from "react";
export function Grid() {
  const [active, setActive] = useState(null);
  async function submit() {
    while (ready) {
      try {
        if (done) break;
        await save();
      } finally {
        setActive(null);
      }
    }
  }
  return submit;
}
