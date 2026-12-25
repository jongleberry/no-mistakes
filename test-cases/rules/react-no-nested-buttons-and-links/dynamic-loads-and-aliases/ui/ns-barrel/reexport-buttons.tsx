import type { ReactNode } from "react";

export function ReexportNsButton({ children }: { children?: ReactNode }) {
  return <button type="button">{children}</button>;
}
