import type { ReactNode } from "react";

export default function UiLegacyIconButton({ children }: { children?: ReactNode }) {
  return <button type="button">{children}</button>;
}
