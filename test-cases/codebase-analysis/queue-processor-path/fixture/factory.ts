export function process(job) {
  if (job.name === "iron") return job.data;
}
export function makeProcessor() {
  return process;
}
export function spawn(queue, handler) {
  return { queue, handler };
}
