import type { ReactNode } from "react";

export function ActionButton({ children }: { children: ReactNode }) {
  return <button type="button">{children}</button>;
}

export const PropsButton = (props: { children: ReactNode }) => (
  <button type="button">
    <span>{props.children}</span>
  </button>
);

export function ItemsLink({ children: label }: { children: ReactNode }) {
  return <a href="/items">{label}</a>;
}

export function Forwarded({ children }: { children: ReactNode }) {
  return <ActionButton>{children}</ActionButton>;
}

export function Spread({ tone, ...rest }: { tone: string; children?: ReactNode }) {
  return <ActionButton {...rest} />;
}

export function Panel({ children }: { children: ReactNode }) {
  return <div>{children}</div>;
}

export function DynamicLink({ href, children }: { href: string; children: ReactNode }) {
  return <a href={href}>{children}</a>;
}

export function Either({ on, children }: { on: boolean; children: ReactNode }) {
  if (on) return <button type="button">{children}</button>;
  return <span>{children}</span>;
}

export function Fallback({ busy, children }: { busy: boolean; children?: ReactNode }) {
  return <button type="button">{busy ? "Wait" : (children ?? "Save")}</button>;
}
