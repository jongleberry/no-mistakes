import { vi } from "vitest";
import { Chip as Tag } from "./chips";
import Strip from "strips";
import * as Icons from "icons";
import { Flag } from "flags";
vi.mock(import("./chips"), () => ({
  Chip: ({ children: text }) => <button>{text}</button>,
}));
vi.mock(import("strips"), () => ({
  default: ({ children }) => <button>{children}</button>,
}));
vi.mock(import("icons"), () => ({
  Icon: ({ children }) => <button>{children}</button>,
}));
vi.mock(import("flags"), () => ({
  Flag: ({ children }) => {
    children = render?.();
    return <button>{children}</button>;
  },
}));
export const plain = <Tag>Pin</Tag>;
export const example = <Strip>Hello</Strip>;
export const viaNamespace = <Icons.Icon>OK</Icons.Icon>;
export const label = <Flag>Go</Flag>;
export const unsafe = <Strip><button>More</button></Strip>;
import { BadgeButton } from "./relayed";
export const direct = <BadgeButton />;
