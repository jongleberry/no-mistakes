import type { ReactNode } from "react";

export function AliasLoadedButton({ children }: { children?: ReactNode }) {
  return <button type="button">{children}</button>;
}
