import { forwardRef, memo, type ReactNode } from "react";

type Props = { children: ReactNode };

export const Referenced = forwardRef<HTMLButtonElement, Props>(function Referenced(
  { children },
  ref,
) {
  return <button ref={ref}>{children}</button>;
});

export const Memoized = memo(function Memoized({ children }: Props) {
  return <button type="button">{children}</button>;
});

interface Typed {
  children: ReactNode;
}
export const Typed = ({ children }: Typed) => <button type="button">{children}</button>;

type Aliased = Props;
export const Aliased = ({ children }: Aliased) => <button type="button">{children}</button>;

export function unrelated() {
  const Memoized = "shadow";
  return Memoized;
}
