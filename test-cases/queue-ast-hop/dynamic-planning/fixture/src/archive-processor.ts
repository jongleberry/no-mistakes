export async function run(job) {
  if (job.name === "<dynamic>") return job.data;
}
