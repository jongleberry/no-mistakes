import type { ReactNode } from "react";

export default function ExtButton({ children }: { children?: ReactNode }) {
  return <button type="button">{children}</button>;
}
