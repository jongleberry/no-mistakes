export function send(queue, job) {
  return queue.add(job, {});
}
