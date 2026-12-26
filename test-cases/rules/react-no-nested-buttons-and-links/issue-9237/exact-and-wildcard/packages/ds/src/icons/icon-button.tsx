import type { ReactNode } from "react";

export function DsIconButton({ children }: { children: ReactNode }) {
  return <button type="button">{children}</button>;
}
