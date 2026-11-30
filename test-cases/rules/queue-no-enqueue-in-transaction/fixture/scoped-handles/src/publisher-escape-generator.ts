import { beginTransaction } from '@sample/transactions'
import { enqueue } from '@sample/jobs'

function* toJobs(jobs: { id: string }[]) {
  for (const job of jobs) {
    enqueue(job)
    yield job
  }
}

export async function iterateInsideHandle() {
  const tx = await beginTransaction()
  for (const job of toJobs([{ id: 'from-generator' }])) {
    void job
  }
  await tx.commit()
}

export async function discardInsideHandle() {
  const tx = await beginTransaction()
  toJobs([{ id: 'from-generator' }])
  await tx.commit()
}
