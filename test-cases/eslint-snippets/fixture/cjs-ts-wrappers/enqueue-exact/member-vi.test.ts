const vi = require("vitest").vi;
const V = require("vitest");
const bound = V.vi;
const { enqueue } = require("@example/jobs");
vi.mocked(enqueue).mockResolvedValue(undefined);
bound.mocked(enqueue).mockResolvedValue(undefined);
