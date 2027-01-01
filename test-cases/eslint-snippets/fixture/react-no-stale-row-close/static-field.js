import { useState } from "react";
export function Grid() {
  const [active, setActive] = useState(null);
  async function submit() {
    await save();
    class Row {
      static saved = setActive(null);
    }
  }
  return submit;
}
