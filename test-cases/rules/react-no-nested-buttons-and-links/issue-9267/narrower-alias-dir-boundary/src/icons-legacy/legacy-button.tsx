import type { ReactNode } from "react";

export default function LegacyIconButton({ children }: { children?: ReactNode }) {
  return <button type="button">{children}</button>;
}
