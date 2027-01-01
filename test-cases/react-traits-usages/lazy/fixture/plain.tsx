import { lazy } from 'react'
import * as R from 'react'
import load from 'next/dynamic'

const Plain = lazy(() => import('./lamp'))
const Star = R.lazy(() => import('./lamp'))
const Wrapped = load(() => import('./lamp').then(m => m.Shade))
export default Wrapped

export function Room() {
  return <><Plain /><Star /></>
}

function Shadow(lazy, load, R) {
  const A = lazy(() => import('./lamp'))
  const B = load(() => import('./lamp'))
  const C = R.lazy(() => import('./lamp'))
  return <><A /><B /><C /></>
}
