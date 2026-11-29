import vt = require("vitest");
const first = vt;
const second = first;
const { test: run } = second;
run.sequential("case", () => {});
