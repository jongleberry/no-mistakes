const SEND = "send";

export default async function process(job) {
  const input = job.data;
  switch (job.name) {
    case SEND:
      return handle(job.data);
    default:
      return save(input);
  }
}
