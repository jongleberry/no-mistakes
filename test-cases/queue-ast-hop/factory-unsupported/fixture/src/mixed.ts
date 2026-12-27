export function enqueueMail(queue, job, data) {
  return queue.add(job, data);
}
