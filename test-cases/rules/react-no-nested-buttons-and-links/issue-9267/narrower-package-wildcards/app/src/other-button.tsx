import type { ReactNode } from "react";

export default function AppOtherButton({ children }: { children?: ReactNode }) {
  return <button type="button">{children}</button>;
}
