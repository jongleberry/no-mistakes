import { useState } from "react";
export function Grid() {
  const [active, setActive] = useState(null);
  async function submit() {
    [...rows[await load()]] = data;
    setActive(null);
  }
  return submit;
}
