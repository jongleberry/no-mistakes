import type { ReactNode } from "react";

export default function ActionButton({ children }: { children?: ReactNode }) {
  return <button type="button">{children}</button>;
}
