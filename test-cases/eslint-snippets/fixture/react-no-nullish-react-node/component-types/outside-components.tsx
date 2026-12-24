import type { PropsWithChildren, ReactNode } from "react";

interface PanelProps {
  icon?: ReactNode;
  title?: string;
}
declare const input: unknown;

// Any function parameter, such as the layout of a Next.js page.
export default function RootLayout({ children }: Readonly<{ children: ReactNode }>) {
  return <body>{children ?? "x"}</body>; // report
}
export function firstIcon(panel: Partial<PanelProps>) {
  return panel.icon ?? "x"; // report
}

// An annotated variable.
const panel: Required<PanelProps> = { icon: "x", title: "x" };
export const icon = panel.icon ?? "x"; // report
export const title = panel.title ?? "x";

// An `as` assertion.
export const body = (input as PropsWithChildren).children ?? "x"; // report
export const label = (input as Readonly<PanelProps>).title ?? "x";

// An interface that extends one of the wrappers.
interface CardProps extends Readonly<PanelProps> {
  footer?: string;
}
export function cardIcon(card: CardProps) {
  return card.icon ?? card.footer; // report
}
export function cardFooter(card: CardProps) {
  return card.footer ?? card.title;
}
