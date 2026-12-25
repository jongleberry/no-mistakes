import type { ReactNode } from "react";

export default function EsmButton({ children }: { children?: ReactNode }) {
  return <button type="button">{children}</button>;
}
