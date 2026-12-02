export type Job = { id: string }

export function formatReceipt(job: Job) {
  return job.id
}

export function noop() {}
