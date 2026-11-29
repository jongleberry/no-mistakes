declare const jobsName: string;
const jobs = require(jobsName);
vi.mocked(jobs.group.enqueue);
