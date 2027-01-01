import { Worker } from 'bullmq'
import { start, again, resume } from './construct'
start({})
new Worker('copies', async job => {
  await again(job.id)
  await resume(job)
  await again('different')
  await again(...job.data)
})
