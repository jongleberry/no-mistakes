import { Worker } from 'bullmq'
import { begin, end } from './construct'
import { refresh } from './maintenance'
begin({})
end({})
new Worker('copies', async job => {
  switch (job.name) {
    case 'begin': return refresh()
    case 'end': return refresh()
  }
})
