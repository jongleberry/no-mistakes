import { mock } from "bun:test";
const { module: replace } = mock;
replace("./dep", () => ({ value: 1 }));
