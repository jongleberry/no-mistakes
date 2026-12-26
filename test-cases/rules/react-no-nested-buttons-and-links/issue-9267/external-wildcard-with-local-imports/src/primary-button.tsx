import type { ReactNode } from "react";

export default function PrimaryButton({ children }: { children?: ReactNode }) {
  return <button type="button">{children}</button>;
}
