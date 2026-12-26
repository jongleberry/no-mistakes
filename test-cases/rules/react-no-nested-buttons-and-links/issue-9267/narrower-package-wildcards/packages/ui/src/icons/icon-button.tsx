import type { ReactNode } from "react";

export default function UiIconButton({ children }: { children?: ReactNode }) {
  return <button type="button">{children}</button>;
}
