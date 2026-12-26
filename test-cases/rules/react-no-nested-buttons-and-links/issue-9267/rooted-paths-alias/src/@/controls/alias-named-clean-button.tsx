import type { ReactNode } from "react";

export default function AliasNamedCleanButton({ children }: { children?: ReactNode }) {
  return <button type="button">{children}</button>;
}
