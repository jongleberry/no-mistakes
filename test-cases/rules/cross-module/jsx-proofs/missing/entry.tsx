import { vi } from "vitest";
import { Tile } from "./tile";
import "./missing";
vi.mock(import("paper-kit"), () => ({
  default: ({ children }) => <button>{children}</button>,
}));
export const page = <Tile {...unknown} />;
