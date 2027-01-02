import { jobs } from './queues.ts'

export const enqueueReal = () => jobs.add('sync', {})
