import type { ReactNode } from "react";

export default function LinkButton({ children }: { children?: ReactNode }) {
  return <a href="/items">{children}</a>;
}
