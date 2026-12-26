import type { ReactNode } from "react";

export default function PluginButton({ children }: { children?: ReactNode }) {
  return <button type="button">{children}</button>;
}
