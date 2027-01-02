import dynamic from 'next/dynamic'

const Spread = dynamic({ loader: () => import('./lamp'), ...options })
const Duplicate = dynamic({ loader: () => import('./lamp'), loader: other })
const Foreign = dynamic(() => import('./lamp').then(({ Lamp }) => other))
const Chain = dynamic(() => import('./lamp').catch(fallback))
const Changed = dynamic(async () => { let mod = await import('./lamp'); return mod.Lamp })
const Wrong = dynamic(async function () { const mod = await import('./lamp'); return other.Lamp })
const Computed = dynamic(() => import(path))
const Indirect = dynamic(() => load())
const Factory = dynamic(() => other.Lamp)
export function View() {
  return <>
    <Spread /><Duplicate /><Foreign /><Chain /><Changed />
    <Wrong /><Computed /><Indirect /><Factory />
  </>
}
