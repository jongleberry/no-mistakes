import { helper } from "./processor-helper";
export async function run(job) {
  if (job.name === "imported") return helper(job.data);
}
