import type { ReactNode } from "react";

export default function BothCjsButton({ children }: { children?: ReactNode }) {
  return <button type="button">{children}</button>;
}
