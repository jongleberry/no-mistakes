export default function fold(job) {
  const { name } = job;
  return handlers[name](job);
}
