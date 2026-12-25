import type { ReactNode } from "react";

export function ExportStarButton({ children }: { children?: ReactNode }) {
  return <button type="button">{children}</button>;
}
