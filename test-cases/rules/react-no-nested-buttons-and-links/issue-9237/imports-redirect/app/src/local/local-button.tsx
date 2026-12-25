import type { ReactNode } from "react";

export default function LocalButton({ children }: { children?: ReactNode }) {
  return <button type="button">{children}</button>;
}
