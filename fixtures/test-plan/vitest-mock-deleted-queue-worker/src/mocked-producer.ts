import { jobs } from './queues.ts'

export const enqueueMocked = () => jobs.add('sync', {})
