import { vi } from "vitest";
import Badge from "badges";
vi.mock(import("badges"), () => ({
  default: ({ children }) => <button>{children}</button>,
}));
export const view = <Badge>Safe</Badge>;
export const Alias = Badge;
