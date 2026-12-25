import { memo, type ReactNode } from "react";

function Primary({ children }: { children: ReactNode }) {
  return <button type="submit">{children}</button>;
}

export default memo(Primary);
