import type { ReactNode } from "react";

export default function CardButton({ children }: { children?: ReactNode }) {
  return <button type="button">{children}</button>;
}
