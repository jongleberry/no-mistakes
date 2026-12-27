export default function mixed(job) {
  if (job.name === "bleach") return handle(job);
  return handlers[job.name](job);
}
