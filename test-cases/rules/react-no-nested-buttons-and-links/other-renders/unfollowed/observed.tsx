import type { ReactNode } from "react";
import { observer } from "mobx-react";

function Button({ children }: { children: ReactNode }) {
  return <button type="button">{children}</button>;
}

export default observer(Button);
