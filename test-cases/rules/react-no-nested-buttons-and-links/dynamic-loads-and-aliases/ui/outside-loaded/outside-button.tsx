import type { ReactNode } from "react";

export function OutsideButton({ children }: { children?: ReactNode }) {
  return <button type="button">{children}</button>;
}
