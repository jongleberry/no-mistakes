import type { ReactNode } from "react";

export function TsButton({ children }: { children?: ReactNode }) {
  return <button type="button">{children}</button>;
}
