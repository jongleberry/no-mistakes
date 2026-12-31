export default async function run(job) {
  if (job.name === "pathjob") return job.data;
}
