const SEND = "send";

export default async function process(job) {
  if (job.name === SEND) return handle(job.data);
  else throw new Error("unknown " + job.name);
}
