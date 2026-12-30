import { vi } from "vitest";
const identity = <T>(value: T) => value;
export const alias = vi;
export const wrapped = identity(vi);
export const local = { doMock(_path: string) {} };
export const unrelated = identity(local);
