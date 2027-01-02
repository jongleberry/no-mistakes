export async function run(job) {
  if (job.name === job.data.kind) return job.data;
}
