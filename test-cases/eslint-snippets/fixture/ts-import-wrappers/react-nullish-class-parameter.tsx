import type * as R from "react";

export const Parameterized = class Slot<Slot extends R.ReactNode> {
  render(value: Slot) {
    return value ?? null;
  }
};
