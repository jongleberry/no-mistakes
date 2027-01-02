import { vi } from "vitest";
import Stamp from "paper-kit";
vi.mock(import("paper-kit"), () => ({
  default: ({ children }) => <button>{children}</button>,
}));
export const sample = <Stamp>OK</Stamp>;
