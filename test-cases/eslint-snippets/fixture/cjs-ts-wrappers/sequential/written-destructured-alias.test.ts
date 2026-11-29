const namespace = require("vitest");
let { test: run } = namespace;
run = replacement;
run.sequential("case", () => {});
