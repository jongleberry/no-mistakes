import { vi } from "vitest";
import Stamp from "paper-kit";
import { mock } from "custom";
mock(import("paper-kit"), () => ({}));
vi.mock("paper-kit", () => ({}));
vi.mock(import("sheets"));
vi.mock(import("sheets"), function () { return {}; });
vi.mock(import("sheets"), async () => ({}));
vi.mock(import("sheets"), () => load());
vi.mock(import("sheets"), () => ({
  other: 1,
  Empty: () => null,
  Full: props => props.children,
  Default: ({ children } = {}) => <button>{children}</button>,
}));
vi.mock(import("paper-kit"), () => ({
  default: ({ children }) => <button>{children}</button>,
}));
export const safe = <Stamp>OK</Stamp>;
export const next = import("paper-kit");
