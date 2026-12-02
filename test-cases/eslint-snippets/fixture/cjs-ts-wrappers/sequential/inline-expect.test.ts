const assertion = require("vitest").expect;
assertion.test.sequential("case", () => {});
require("vitest").default.expect.test.sequential("default assertion member", () => {});
require("vitest").default.sequential("default namespace is not a runner", () => {});
