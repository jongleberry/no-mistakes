import type { FC, PropsWithChildren, ReactNode } from "react";
import type * as React from "./other-library";
import type { CardProps, Simplify } from "./card";

type Maybe<T> = T | null;
interface ButtonProps {
  children?: string;
  size: number;
}
interface PanelProps {
  icon?: ReactNode;
  size?: number;
}
interface RenderProps {
  children(text: string): ReactNode;
}
interface TextProps {
  [name: string]: string;
}
interface SmallButtonProps extends Omit<ButtonProps, "size"> {
  icon?: ReactNode;
}
type LinkProps = { href: string; children?: string };
declare const slot: unique symbol;

// The argument declares another `children`, or the rule cannot read it.
export const Omitted = ({ children }: PropsWithChildren<Omit<ButtonProps, "size">>) =>
  children ?? "x";
export const Picked = ({ children }: PropsWithChildren<Pick<ButtonProps, "children">>) =>
  children ?? "x";
export const Either = ({ children }: PropsWithChildren<ButtonProps | LinkProps>) => children ?? "x";
export const Nullable = ({ children }: PropsWithChildren<Maybe<ButtonProps>>) => children ?? "x";
export const Render = ({ children }: PropsWithChildren<RenderProps>) => children ?? (() => "x");
export const Overload = ({ children }: PropsWithChildren<{ children(): string }>) => children ?? "x";
export const Text = ({ children }: PropsWithChildren<TextProps>) => children ?? "x";
export const Computed = ({ children }: PropsWithChildren<{ [slot]: string }>) => children ?? "x";
export const Applied = ({ children }: PropsWithChildren<Simplify<ButtonProps>>) => children ?? "x";
export const Frozen = ({ children }: Readonly<PropsWithChildren<Partial<ButtonProps>>>) =>
  children ?? "x";
export const Extended = ({ children }: PropsWithChildren<SmallButtonProps>) => children ?? "x";
export const Joined = ({ children }: Omit<ButtonProps, "size"> & PropsWithChildren) =>
  children ?? "x";
export const Inside: FC<Omit<ButtonProps, "size"> & PanelProps> = ({ icon }) => icon ?? "x";

// This React is not the react package.
export const Other = ({ children }: React.PropsWithChildren) => children ?? "x";
export const OtherComponent: React.FC<PanelProps> = ({ icon }) => icon ?? "x";

// The argument was read and declares no `children`, or it is a plain imported type.
export const Read = ({ children }: PropsWithChildren<PanelProps>) => children ?? "x"; // report
export const Empty = ({ children }: PropsWithChildren<{}>) => children ?? "x"; // report
export const Handler = ({ children }: PropsWithChildren<{ onClose(): void }>) => children ?? "x"; // report
export const Shared = ({ children }: PropsWithChildren<Readonly<CardProps>>) => children ?? "x"; // report
export const Own: FC<SmallButtonProps> = ({ icon }) => icon ?? "x"; // report
export const OwnWrapped = ({ icon }: PropsWithChildren<SmallButtonProps>) => icon ?? "x"; // report
export const Direct = ({ icon }: CardProps & PanelProps) => icon ?? "x"; // report
