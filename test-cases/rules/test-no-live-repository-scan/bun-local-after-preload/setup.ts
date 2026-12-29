import { mock } from "bun:test";
import "./shelf";
mock.module("./shelf", () => ({ size: () => 0 }));
