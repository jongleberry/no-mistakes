import type { ReactNode } from "react";

export default function SubmitButton({ children }: { children?: ReactNode }) {
  return <button type="button">{children}</button>;
}
