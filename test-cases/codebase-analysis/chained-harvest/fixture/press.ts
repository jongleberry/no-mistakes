import { harvest } from './orchard'
harvest.call(undefined).then(console.log)
harvest.apply(undefined, [])
