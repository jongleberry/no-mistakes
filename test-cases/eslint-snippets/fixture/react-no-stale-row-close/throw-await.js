import { useState } from "react";
export function Grid() {
  const [active, setActive] = useState(null);
  async function submit() {
    try {
      throw await save();
    } finally {
      setActive(null);
    }
  }
  return submit;
}
