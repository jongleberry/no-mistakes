import type { ReactNode } from "react";

export default function ExtCleanButton({ children }: { children?: ReactNode }) {
  return <button type="button">{children}</button>;
}
