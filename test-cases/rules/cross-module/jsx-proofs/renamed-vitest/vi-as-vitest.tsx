import { vi as vitest } from "vitest";
import Badge from "badge-kit";

vitest.mock(import("badge-kit"), () => ({
  default: ({ children }) => <button>{children}</button>,
}));

export const unsafe = <Badge>{ready ? "OK" : render?.()}</Badge>;
