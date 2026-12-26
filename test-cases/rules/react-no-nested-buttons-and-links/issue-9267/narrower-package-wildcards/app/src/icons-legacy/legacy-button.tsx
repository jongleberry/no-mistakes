import type { ReactNode } from "react";

export default function AppLegacyIconButton({ children }: { children?: ReactNode }) {
  return <button type="button">{children}</button>;
}
