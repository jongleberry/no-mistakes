import { enqueue } from "@example/jobs";
let { vi } = require("vitest");
vi = { mocked() {} };
vi.mocked(enqueue).mockResolvedValue(undefined);
let { enqueue: job } = require("@example/jobs");
job = function local() {};
import { vi as runner } from "vitest";
runner.mocked(job).mockResolvedValue(undefined);
