import dynamic from 'next/dynamic'
import { lazy } from 'react'
const Choice = lazy(() => flag ? import('./other') : import('./third'))
const Pick = dynamic(() => import('@lights').then(m => pick(m)))
const External = dynamic(() => import('some-chart').then(m => pick(m)))
const Mixed = lazy(() => flag ? import('./third') : import(path))
export const Opaque = lazy(() => chunk.promise)
const load = () => import('./lamp')
export function Shadow(load) {
  const Hidden = dynamic(load)
  return <Hidden />
}
let mutable = () => import('./other')
mutable = () => import('./third')
const Changed = lazy(mutable)
export function Screen() {
  return <><Choice /><Pick /><External /><Mixed /><Opaque /><Changed /></>
}
