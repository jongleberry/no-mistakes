import { forwardRef, memo, type ReactNode } from "react";

const Referenced = forwardRef<HTMLButtonElement, { children: ReactNode }>(function Referenced(
  { children },
  ref,
) {
  return <button ref={ref}>{children}</button>;
});

const Memoized = memo(function Memoized({ children }: { children: ReactNode }) {
  return <button type="button">{children}</button>;
});

export const SameFile = () => (
  <>
    <Referenced>
      <a href="/x">forwardRef here</a>
    </Referenced>
    <Memoized>
      <a href="/x">memo here</a>
    </Memoized>
  </>
);
