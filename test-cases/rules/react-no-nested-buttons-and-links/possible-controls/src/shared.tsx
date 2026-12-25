import type { ReactNode } from "react";

type Props = { href?: string; children: ReactNode };

export function Action({ href, children }: Props) {
  if (href) return <a href={href}>{children}</a>;
  return <button type="button">{children}</button>;
}

export function AppLink({ href, children }: Props) {
  return <a href={href}>{children}</a>;
}
