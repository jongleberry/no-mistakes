import { useState } from "react";
export function Grid() {
  const [active, setActive] = useState(null);
  async function submit() {
    [rows[await load()] = 0] = data;
    setActive(null);
  }
  return submit;
}
