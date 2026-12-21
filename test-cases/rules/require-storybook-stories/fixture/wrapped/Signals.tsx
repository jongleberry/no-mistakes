import React, { forwardRef, memo, memo as cacheView, lazy } from "react";

export const Quiet = memo(() => null);
export const Relay = forwardRef(function RelayView() {
  return null;
});
export const Nested = React.memo(React.forwardRef(() => null));
export const Aliased = memo(cacheView(() => null));
export const Visible = memo(() => <section />, () => null);
export const Toggle = forwardRef(({ open }, ref) => {
  if (!open) return null;
  return <aside ref={ref} />;
});
export const Deferred = lazy(() => null);
