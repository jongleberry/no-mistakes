const SEND = "send";

export default async function process(job) {
  const data = job.data;
  if (job.name === SEND) return handle(job.data);
}
