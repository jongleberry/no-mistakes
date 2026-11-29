declare const jobsName: string;
let jobs = require(jobsName);
vi.fn<typeof jobs.enqueue>();
