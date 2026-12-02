const spec = "vitest";
const vt = require(spec);
vt.vi.mock.apply(vt.vi, ["./dep"]);
