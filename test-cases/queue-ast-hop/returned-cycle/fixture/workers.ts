import { Worker } from 'glide-mq'
import { draft, proof } from './construct'
new Worker('draft', async job => proof(job.data))
new Worker('proof', async job => draft(job.data))
