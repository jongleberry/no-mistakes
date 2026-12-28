const SEND = "send";

export default async function process(job) {
  if (job.name === SEND) return handle(job.data);
  if (job.data.dryRun) return;
}
