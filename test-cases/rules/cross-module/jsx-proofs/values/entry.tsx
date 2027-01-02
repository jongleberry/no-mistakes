import { vi } from "vitest";
import { Marker as Mark } from "paper-kit";
import { Marker as Other } from "other-kit";
import { Item as Renamed, Tab, Tray, Bar } from "./shapes";
vi.mock(import("paper-kit"), () => ({
  Marker: ({ children: label }) => <button>{label}</button>,
}));
vi.mock(import("other-kit"), () => ({
  Marker: ({ children }) => <button>{children}</button>,
}));
export const ok = <Mark>Save</Mark>;
export const alias = Other;
export const page = <Renamed caption="OK" />;
export const maybe = <Tab {...(flag ? { title: "Go" } : supplied)} />;
export const escape = flag ? Tray : Bar;
function shadow(Mark, Renamed) {
  return <Mark><Renamed {...dynamic} /></Mark>;
}
function fake(vi) {
  vi.mock(import("paper-kit"), () => ({
    Marker: ({ children }) => <button>{children}</button>,
  }));
}
