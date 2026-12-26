import type { ReactNode } from "react";

export default function LinkButton({ children }: { children?: ReactNode }) {
  return <button type="button">{children}</button>;
}
