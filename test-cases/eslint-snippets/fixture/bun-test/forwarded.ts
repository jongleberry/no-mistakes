import { mock } from "bun:test";
mock.module.call(mock, "./first", () => ({ value: 1 }));
mock.module.apply(mock, ["./second", () => ({ value: 2 })]);
