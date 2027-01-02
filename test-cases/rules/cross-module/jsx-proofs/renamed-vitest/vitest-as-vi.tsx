import { vitest as vi } from "vitest";
import Glyph from "paper-kit";

vi.mock(import("paper-kit"), () => ({
  default: ({ children }) => <button>{children}</button>,
}));

export const unsafe = <Glyph>{ready ? "OK" : render?.()}</Glyph>;
