import { Worker } from 'glide-mq'
new Worker('studio', async job => {
  if (job.name === 'poster' || job.name === 'proof') return job.data
})
new Worker('gallery', async job => job.data)
