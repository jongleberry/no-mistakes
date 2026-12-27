export function process(job) {
  if (job.name === "iron") return job.data;
}
export function makeProcessor() {
  return process;
}
