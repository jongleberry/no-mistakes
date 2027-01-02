import { Worker } from 'glide-mq'
new Worker('art', async job => {
  if (job.name === 'poster') return job.data
  if (job.name === 'banner') return job.data
  if (job.name === 'tile') return job.data
})
