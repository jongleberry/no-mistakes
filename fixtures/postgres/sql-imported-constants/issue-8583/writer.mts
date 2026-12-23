import { pushedElsewhere } from './pushed.mts'
import { pushedThroughBarrel } from './pushed-barrel.mts'
;(pushedElsewhere as unknown as string[]).push('z')
;(pushedThroughBarrel as unknown as string[]).push('z')
