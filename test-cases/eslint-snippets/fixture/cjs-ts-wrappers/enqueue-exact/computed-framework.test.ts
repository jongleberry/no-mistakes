declare const frameworkName: string;
declare const jobsName: string;
const vi = require(frameworkName)["vi"];
const jobs = require(jobsName);
vi.mocked(jobs.enqueue).mockResolvedValue(undefined);
