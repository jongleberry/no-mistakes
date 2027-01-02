import { vi } from "vitest";
import { Chip } from "./chips";
import { leak } from "./helper-export-type";
vi.mock(import("./chips"), () => ({
  Chip: ({ children }) => <button>{children}</button>,
}));
export const ok = <Chip>Safe</Chip>;
export const bad = leak({ children: <a href="/">Nested</a> });
