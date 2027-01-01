import { useState } from "react";
export function Grid() {
  const [active, setActive] = useState(null);
  async function submit() {
    class Row {
      load = async () => await save();
    }
    setActive(null);
  }
  return submit;
}
