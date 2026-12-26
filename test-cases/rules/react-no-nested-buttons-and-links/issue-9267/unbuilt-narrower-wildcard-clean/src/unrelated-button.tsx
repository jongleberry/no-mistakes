import type { ReactNode } from "react";

export default function UnrelatedButton({ children }: { children?: ReactNode }) {
  return <button type="button">{children}</button>;
}
