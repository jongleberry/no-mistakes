import { vi } from "vitest";
import { Chip } from "paper-kit";
import { leak } from "./helper-namespace-type";
vi.mock(import("paper-kit"), () => ({
  Chip: ({ children }) => <button>{children}</button>,
}));
export const ok = <Chip>Safe</Chip>;
export const bad = leak.Chip({ children: <a href="/">Nested</a> });
