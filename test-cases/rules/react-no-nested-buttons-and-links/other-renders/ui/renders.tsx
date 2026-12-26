import { cloneElement, type ReactElement, type ReactNode } from "react";

export function AsChild({ asChild, children, ...props }: { asChild?: boolean; children: any }) {
  if (asChild) return cloneElement(children, props);
  return <button type="button">{children}</button>;
}

export function TernaryReturn({ wrap, children }: { wrap: boolean; children: ReactNode }) {
  return wrap ? <button type="button">{children}</button> : children;
}

export const ArrowBody = ({ wrap, children }: { wrap: boolean; children: ReactNode }) =>
  wrap ? <button type="button">{children}</button> : children;

export function OrOutside({ on, children }: { on: boolean; children: ReactNode }) {
  if (on) return <button type="button">{children}</button>;
  return <span>{children || "-"}</span>;
}

export function Passed({ on, children }: { on: boolean; children: ReactElement }) {
  if (on) return <button type="button">{children}</button>;
  return decorate(children);
}

export function Guarded({ children }: { children?: ReactNode }) {
  if (!children) return null;
  return children ? <button type="button">{children || "Save"}</button> : null;
}

declare function decorate(node: ReactElement): ReactElement;
