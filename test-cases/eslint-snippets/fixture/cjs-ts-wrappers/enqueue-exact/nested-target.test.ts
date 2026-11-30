declare const jobsName: string;
const jobs = require(jobsName);
vi.mocked(jobs.group.enqueue);
const { group } = require(jobsName);
const alias = group;
vi.fn<typeof alias.enqueue>();
let { send } = require(jobsName);
vi.fn<typeof send>();
