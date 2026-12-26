import type { ReactNode } from "react";

export default function IconButton({ children }: { children?: ReactNode }) {
  return <button type="button">{children}</button>;
}
