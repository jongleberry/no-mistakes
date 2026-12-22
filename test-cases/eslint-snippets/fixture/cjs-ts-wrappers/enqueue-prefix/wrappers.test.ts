import { vi } from "vitest";
import { enqueueJob } from "@example/jobs";
(vi.mocked as typeof vi.mocked)(enqueueJob).mockResolvedValue(undefined);
(vi as typeof vi).mocked(enqueueJob).mockResolvedValue(undefined);
(vi.fn<typeof enqueueJob>)();
