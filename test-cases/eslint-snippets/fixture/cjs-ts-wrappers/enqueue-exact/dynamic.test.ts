import { vi } from "vitest";
const spec = "@example/jobs";
const jobs = require(spec);
vi.mocked(jobs.enqueue).mockResolvedValue(undefined);
vi.mocked(require("@example/jobs").enqueue).mockResolvedValue(undefined);
vi.fn<typeof jobs.enqueue>();
// no-mistakes-disable-next-line test-no-typed-enqueue-fake -- dynamic job module
vi.mocked(jobs.enqueue).mockResolvedValue(undefined);
vi.mocked(require(spec)["enqueue"]).mockResolvedValue(undefined);
vi.mocked(jobs["enqueue"]).mockResolvedValue(undefined);
vi.mocked(require(spec).default.enqueue).mockResolvedValue(undefined);
vi.mocked(jobs.enqueue).mockClear();
