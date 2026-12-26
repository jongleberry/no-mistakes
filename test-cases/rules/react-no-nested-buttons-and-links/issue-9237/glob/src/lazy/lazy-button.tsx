import type { ReactNode } from "react";

export default function LazyButton({ children }: { children?: ReactNode }) {
  return <button type="button">{children}</button>;
}
