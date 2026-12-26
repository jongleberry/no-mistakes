import type { ReactNode } from "react";

export default function AppButton({ children }: { children?: ReactNode }) {
  return <button type="button">{children}</button>;
}
