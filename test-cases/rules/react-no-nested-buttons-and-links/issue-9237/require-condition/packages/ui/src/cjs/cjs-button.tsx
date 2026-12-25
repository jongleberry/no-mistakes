import type { ReactNode } from "react";

export default function CjsButton({ children }: { children?: ReactNode }) {
  return <button type="button">{children}</button>;
}
