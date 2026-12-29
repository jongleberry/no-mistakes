import { mock } from "bun:test";
import { duringSetup } from "./archive";
mock.module("./archive", () => ({ size: () => 0 }));
duringSetup();
mock.module("./archive", () => ({ duringSetup: () => Promise.resolve([]) }));
