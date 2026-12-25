import type { ReactNode } from "react";

export function IconButton({ children }: { children: ReactNode }) {
  return <button type="button">{children}</button>;
}
