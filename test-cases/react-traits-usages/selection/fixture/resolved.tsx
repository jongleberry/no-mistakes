import dynamic from 'next/dynamic'
import { lazy } from 'react'
import { Fallback } from './fallback'

export const load = () => import('./lamp').then(m => m.Lamp)
function fetchLight() { return import('./lamp') }
const A = dynamic(load, { loading: () => null })
const B = lazy(load)
const C = lazy(fetchLight)
const D = lazy(async () => { const m = await import('./lamp'); return { default: m.Lamp } })
const E = lazy(async () => { const { Lamp } = await import('./lamp'); return { default: Lamp } })
const F = lazy(() => import('./lamp').then(m => ({ default: m.Lamp })).catch(() => ({ default: Fallback })))
export function Panel() { return <div /> }
const Local = dynamic(() => Promise.resolve(Panel))
export function preload() { return load() }
export function View() {
  return <>
    <A />
    <B />
    <C />
    <D />
    <E />
    <F />
    <Local />
  </>
}
