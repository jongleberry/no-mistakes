import { lazy } from 'react'
import DirectLazy from './default_lazy'
import DirectDynamic from './default_dynamic'
import { LazyRelay, DynamicRelay } from './barrel'
import { Fallback } from './fallback'

const WithThenFallback = lazy(() =>
  import('./lamp').then(
    m => ({ default: m.Shade }),
    () => ({ default: Fallback }),
  ),
)

export function View(Slot) {
  return (
    <>
      <DirectLazy />
      <DirectDynamic />
      <LazyRelay />
      <DynamicRelay />
      <WithThenFallback />
      <Slot />
    </>
  )
}
