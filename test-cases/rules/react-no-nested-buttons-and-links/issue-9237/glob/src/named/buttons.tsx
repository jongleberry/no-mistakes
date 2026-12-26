import type { ReactNode } from "react";

export function PickedButton({ children }: { children?: ReactNode }) {
  return <button type="button">{children}</button>;
}

export function CleanSiblingButton({ children }: { children?: ReactNode }) {
  return <button type="button">{children}</button>;
}
