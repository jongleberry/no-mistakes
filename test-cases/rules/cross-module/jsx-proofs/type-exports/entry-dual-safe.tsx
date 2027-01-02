import { vi } from "vitest";
import { view } from "./helper-dual-safe";
vi.mock(import("./chips"), () => ({
  Tag: ({ children }) => <button>{children}</button>,
}));
export const out = view;
