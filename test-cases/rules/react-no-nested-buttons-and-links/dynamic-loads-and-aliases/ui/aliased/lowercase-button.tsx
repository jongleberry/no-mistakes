import type { ReactNode } from "react";

export function LowercaseButton({ children }: { children?: ReactNode }) {
  return <button type="button">{children}</button>;
}
