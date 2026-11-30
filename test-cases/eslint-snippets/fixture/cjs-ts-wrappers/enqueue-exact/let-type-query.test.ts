declare const jobsName: string;
let jobs = require(jobsName);
vi.fn<typeof jobs.enqueue>();
const namespace = require(jobsName);
const alias = namespace;
vi.fn<typeof alias.enqueue>();
