import type { ReactNode } from "react";

export function NsMemberButton({ children }: { children?: ReactNode }) {
  return <button type="button">{children}</button>;
}
