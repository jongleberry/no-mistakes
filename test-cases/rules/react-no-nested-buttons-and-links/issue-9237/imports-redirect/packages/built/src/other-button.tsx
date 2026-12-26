import type { ReactNode } from "react";

export default function OtherButton({ children }: { children?: ReactNode }) {
  return <button type="button">{children}</button>;
}
