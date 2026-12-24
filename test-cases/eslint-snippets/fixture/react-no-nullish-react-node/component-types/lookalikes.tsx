import { memo as cache } from "./cache";
import { forwardRef, memo, type FC, type PropsWithChildren, type ReactNode } from "react";
import type { CardProps } from "./card";

interface PanelProps {
  icon?: ReactNode;
  title?: string;
}

export const Title: FC<PanelProps> = ({ title }) => title ?? "x";
export const TitleMember: FC<PanelProps> = (props) => props.title ?? "x";
export const RefTitle = forwardRef<HTMLElement, PanelProps>(({ title }, ref) => title ?? ref);
export const MemoTitle = memo<PanelProps>(({ title }) => title ?? "x");
export const Text = ({ title }: Readonly<PanelProps>) => title ?? "x";
export const PartialText = ({ title }: Partial<PanelProps>) => title ?? "x";
export const FullText = ({ title }: Required<PanelProps>) => title ?? "x";
export const ChildText = ({ title }: PropsWithChildren<PanelProps>) => title ?? "x";
export const StringChild = ({ children }: PropsWithChildren<{ children: string }>) =>
  children ?? "x";

export const OwnType: FC<PanelProps> = ({ icon }: { icon?: string }) => icon ?? "x";
export const External: FC<CardProps> = ({ icon }) => icon ?? "x";
export const ExternalMember = ({ icon }: Readonly<CardProps>) => icon ?? "x";
export const Bare: FC = ({ icon }) => icon ?? "x";
export const Untyped = memo(({ icon }) => icon ?? "x");
export const NoArgument = ({ icon }: Partial) => icon ?? "x";
export const OtherLibrary = cache<PanelProps>(({ icon }) => icon ?? "x");
export const Comparator = memo<PanelProps>(Title, ({ icon }) => icon ?? "x");
export const SecondParam: FC<PanelProps> = (props, { icon }) => icon ?? "x";
export const Items: Array<PanelProps> = ({ icon }) => icon ?? "x";

export function shadowed() {
  type FC<T> = (props: { icon?: string }) => T;
  type Readonly<T> = { icon?: string; value: T };
  interface PropsWithChildren<T> {
    children?: string;
    value: T;
  }
  const memo = <T,>(render: (props: { icon?: string }) => T) => render;
  const Local: FC<PanelProps> = ({ icon }) => icon ?? "x";
  const Frozen = ({ icon }: Readonly<PanelProps>) => icon ?? "x";
  const Child = ({ children }: PropsWithChildren<PanelProps>) => children ?? "x";
  const Cached = memo<PanelProps>(({ icon }) => icon ?? "x");
  return [Local, Frozen, Child, Cached];
}
