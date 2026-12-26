import type { ReactNode } from "react";

export default function UiButton({ children }: { children?: ReactNode }) {
  return <button type="button">{children}</button>;
}
