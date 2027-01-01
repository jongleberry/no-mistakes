import { useState } from "react";
export function Grid() {
  const [active, setActive] = useState(null);
  async function submit() {
    while (ready && (await more())) {
      setActive(null);
    }
    setActive(null);
  }
  return submit;
}
