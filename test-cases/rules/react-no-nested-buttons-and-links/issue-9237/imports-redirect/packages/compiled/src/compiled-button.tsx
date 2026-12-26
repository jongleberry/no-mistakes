import type { ReactNode } from "react";

export default function CompiledButton({ children }: { children?: ReactNode }) {
  return <button type="button">{children}</button>;
}
