import { useState } from "react";
export function Grid() {
  const [active, setActive] = useState(null);
  async function submit() {
    switch (x) {
      case "edit":
        await save();
        return;
      default:
        setActive(null);
    }
  }
  return submit;
}
