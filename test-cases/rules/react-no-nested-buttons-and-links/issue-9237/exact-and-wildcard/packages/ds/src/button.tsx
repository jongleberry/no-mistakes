import type { ReactNode } from "react";

export function DsButton({ children }: { children: ReactNode }) {
  return <button type="button">{children}</button>;
}
