import { vi } from "vitest";
import { Tile as Card } from "./tile";
vi.mock(import("paper-kit"), () => ({
  default: ({ children }) => <button>{children}</button>,
}));
export const example = <Card title="Draft" />;
