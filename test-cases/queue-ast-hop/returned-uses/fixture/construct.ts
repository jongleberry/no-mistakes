import { Queue } from 'glide-mq'
import { sender } from './factory'
export const q = new Queue('art')
export const send = sender({ queue: q, name: 'poster' })
