import type { ReactNode } from "react";

export function Valued({ children }: { children: ReactNode }) {
  return <button type="button">{children}</button>;
}

function Inner({ children }: { children: ReactNode }) {
  return <button type="button">{children}</button>;
}

export function Outer({ children }: { children: ReactNode }) {
  return <Inner>{children}</Inner>;
}
