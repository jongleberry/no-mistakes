export async function printLabel(job) {
  if (job.name === "label") return job.data.id;
  return [job.name;
}
