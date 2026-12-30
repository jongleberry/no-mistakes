import { vi } from "vitest";
const runner = vi;
runner.doMock("./clock");
export const load = () => import("./clock");
