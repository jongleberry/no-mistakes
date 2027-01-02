import { vi } from "vitest";
import Paper from "sheets";
import { Badge } from "paper-kit";
import { Button } from "./button";
vi.mock(import("sheets"), () => ({
  default: ({ children }) => <button>{children}</button>,
}));
export function Through({ children }) {
  return <Paper>{children}</Paper>;
}
export const one = <Button title="Hi" />;
export const two = <Badge {...source} />;
export const later = import("./button");
vi.mock?.(import("maybe"), () => ({
  default: ({ children }) => <button>{children}</button>,
}));
vi.mock(import("empty"), () => ({
  default: ({ children }) => <button>{children}</button>,
}));
vi.mock(import("complex"), () => ({
  ...other,
  default: ({ children }) => <button>{children}</button>,
}));
function Direct(props) {
  return <div {...props} />;
}
export const definite = <Direct {...{ "data-testid": "old" }} />;
export const pass = <Button />;
