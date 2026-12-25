import { direct } from './direct-barrel.mts'
import { alias } from './renamed-barrel.mts'
import { chained } from './chain-outer.mts'
import { again } from './loop-a.mts'
import { extra } from './shared-barrel.mts'
import { catalog } from './catalog-barrel.mts'
;(direct as unknown as string[]).push('z')
;(alias as unknown as string[]).push('z')
;(chained as unknown as string[]).push('z')
;(again as unknown as string[]).push('z')
;(extra as unknown as string[]).push('z')
;(catalog.cat as { table: string }).table = 'eels'
