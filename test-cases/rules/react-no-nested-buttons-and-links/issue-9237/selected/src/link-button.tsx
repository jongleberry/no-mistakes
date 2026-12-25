import type { ReactNode } from "react";

export function LinkButton({ children }: { children?: ReactNode }) {
  return <a href="/items">{children}</a>;
}
