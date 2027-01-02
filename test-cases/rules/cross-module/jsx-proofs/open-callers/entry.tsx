import { vi } from "vitest";
import { Banner, Seal, Panel, Row } from "./widgets";
import Glyph from "paper-kit";
vi.mock(import("paper-kit"), () => ({
  default: ({ children }) => <button>{children}</button>,
}));
export const known = <Banner title="OK" />;
export const unknown = <Banner {...runtime} />;
export const escaped = Seal;
export const optional = Panel?.({});
export const pass = <Row data-testid="legacy" />;
export const safe = <Glyph>Print</Glyph>;
export const unsafe = <Glyph>{ready ? "OK" : render?.()}</Glyph>;
export const nested = <button><a href="/">Home</a></button>;
