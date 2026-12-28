const SEND = "send";

export default async function process(job) {
  if (job.name === SEND) return handle(job.data);
  const result = enabled && save(job.data);
}
