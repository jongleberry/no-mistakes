import { SEND } from "./names";

export default async function process(job) {
  if (job.name === SEND) return handle(job.data);
  if (job.data.dryRun) return;
}
