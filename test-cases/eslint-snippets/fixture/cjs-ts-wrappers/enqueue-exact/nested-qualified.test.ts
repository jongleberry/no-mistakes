import { vi } from "vitest";
const spec = "@example/jobs";
const jobs = require(spec);
vi.fn<typeof jobs.group.enqueue>();

let { group } = require(spec);
vi.fn<typeof group.enqueue>();
const { group: constantGroup } = require(spec);
vi.fn<typeof constantGroup.enqueue>();
