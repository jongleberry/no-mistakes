import { spawn } from "./factory";
function handle(job) {
  return job.data;
}
spawn("linen", handle);
