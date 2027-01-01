import { useState } from "react";
export function Grid() {
  const [active, setActive] = useState(null);
  async function submit() {
    while (await more()) {}
    setActive(null);
  }
  return submit;
}
