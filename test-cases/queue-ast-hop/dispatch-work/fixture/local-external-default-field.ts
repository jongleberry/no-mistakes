const SEND = "send";

export default async function process(job) {
  const { id } = job.data;
  switch (job.name) {
    case SEND:
      return handle(job.data);
    default:
      return save(id);
  }
}
