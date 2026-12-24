import { forwardRef, memo, type FC, type PropsWithChildren, type ReactNode } from "react";

type Maybe<T> = T | null;
type Option<T> = { value: T };
type Slots<T> = { icon?: T };

interface CardProps {
  title?: Maybe<string>;
  size?: Option<number>;
  side: "icon" | "title";
  icon?: ReactNode;
}

// The rule cannot tell what a generic alias holds, so these stay silent.
export const Typed: FC<CardProps> = ({ title }) => <p>{title ?? "x"}</p>;
export const Member: FC<CardProps> = (props) => <p>{(props.size ?? { value: 1 }).value}</p>;
export const Cached = memo<CardProps>(({ title }) => <p>{title ?? "x"}</p>);
export const Forwarded = forwardRef<HTMLElement, CardProps>(({ title }) => <p>{title ?? "x"}</p>);
export const Frozen = ({ title }: Readonly<{ title?: Maybe<string> }>) => <p>{title ?? "x"}</p>;
export const Nested = ({ title }: PropsWithChildren<CardProps>) => <p>{title ?? "x"}</p>;
export const Unfilled = ({ icon }: Readonly<Slots>) => <p>{icon ?? "x"}</p>;
export const Whole: FC<Maybe<CardProps>> = (props) => <p>{(props ?? { title: "x" }).title}</p>;
export const Narrowed = ({ children }: PropsWithChildren & { children: string }) => (
  <p>{children ?? "x"}</p>
);
export const Replaced: FC<CardProps & { label: string }> = (props) => {
  let icon = props.icon;
  if (props.label) icon = props.label;
  return <p>{icon ?? "x"}</p>;
};
export const Picked: FC<CardProps> = (props) => {
  const { [props.side]: slot } = props;
  return <p>{slot ?? "x"}</p>;
};

// A proven ReactNode next to them is still reported.
export const Icon: FC<CardProps> = ({ title, icon }) => (
  <p title={title ?? "x"}>{icon ?? "x"}</p> // report
);
export const Both = ({ icon }: Readonly<{ icon?: string }> & { icon?: ReactNode }) => {
  return <p>{icon ?? "x"}</p>; // report
};

// Written on the parameter itself, the same types keep their finding.
export const Direct = ({ title }: CardProps) => <p>{title ?? "x"}</p>; // unanalyzable
export const DirectMember = (props: CardProps) => props.size ?? { value: 1 }; // unanalyzable
