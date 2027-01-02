import { useState } from "react";
export function Grid() {
  const [active, setActive] = useState(null);
  async function submit() {
    for await (const x of stream(setActive(null))) {
    }
    return;
  }
  return submit;
}
