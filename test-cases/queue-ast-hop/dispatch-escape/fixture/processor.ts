export default async function process(job) {
  if (job.name === "send") return send(job.data);
  dispatch(job);
}
