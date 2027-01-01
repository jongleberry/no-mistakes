import { vi } from "vitest";
const wrap = <T>(value: T) => value;
const runner = wrap(vi);
runner.doMock("./clock");
