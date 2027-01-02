import { vi } from "vitest";
import Stamp from "paper-kit";
vi.mock(import("paper-kit"), () => ({
  default: ({ children }) => <button>{children}</button>,
}));
export const safe = <Stamp>OK</Stamp>;
export const load = () => import(selected);
