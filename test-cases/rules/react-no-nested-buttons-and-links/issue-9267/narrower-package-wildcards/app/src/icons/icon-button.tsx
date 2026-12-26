import type { ReactNode } from "react";

export default function AppIconButton({ children }: { children?: ReactNode }) {
  return <button type="button">{children}</button>;
}
