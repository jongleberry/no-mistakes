import type { ReactNode } from "react";

export default function BuiltButton({ children }: { children?: ReactNode }) {
  return <button type="button">{children}</button>;
}
