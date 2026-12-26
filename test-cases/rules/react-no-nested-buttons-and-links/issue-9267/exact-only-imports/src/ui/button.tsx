import type { ReactNode } from "react";

export default function WidgetButton({ children }: { children?: ReactNode }) {
  return <button type="button">{children}</button>;
}
