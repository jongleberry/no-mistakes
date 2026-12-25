import { Queue } from "bullmq";
import { ordersQueue } from "./orders";

export const jobs = new Queue("jobs");
const listedJobs = new Queue("listed-jobs");
export { listedJobs };
const defaultJobs = new Queue("default-jobs");
export default defaultJobs;

export function shadow() {
  const jobs = ordersQueue;
  const listedJobs = ordersQueue;
  const defaultJobs = ordersQueue;
  return [jobs, listedJobs, defaultJobs];
}
