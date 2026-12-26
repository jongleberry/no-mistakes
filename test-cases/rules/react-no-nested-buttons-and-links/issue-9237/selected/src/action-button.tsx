import type { ReactNode } from "react";

export function ActionButton({ children }: { children?: ReactNode }) {
  return <button type="button">{children}</button>;
}
