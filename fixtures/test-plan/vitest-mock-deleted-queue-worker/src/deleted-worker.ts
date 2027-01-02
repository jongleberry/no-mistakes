import { Worker } from 'glide-mq'

new Worker('jobs', async (job) => {
  if (job.name === 'sync') return job.data
})
