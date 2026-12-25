import defaultJobs, { jobs, listedJobs } from "./jobs";

export function run() {
  jobs.add("direct", {});
  listedJobs.add("listed", {});
  defaultJobs.add("asDefault", {});
}
