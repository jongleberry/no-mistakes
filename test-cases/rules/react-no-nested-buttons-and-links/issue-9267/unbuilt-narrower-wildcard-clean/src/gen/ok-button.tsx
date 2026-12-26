import type { ReactNode } from "react";

export default function OkButton({ children }: { children?: ReactNode }) {
  return <button type="button">{children}</button>;
}
