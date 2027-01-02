import dynamic from 'next/dynamic'
import React, { lazy as defer } from 'react'
import { Wrapped } from './wrapper'
import { Relay } from './barrel'

const Async = dynamic(async () => (await import('./lamp')).Lamp)
const Block = dynamic(async () => { return (await import('./lamp')).Lamp })
const Local = dynamic(async () => { const mod = await import('./lamp'); return mod.Lamp })
const Pick = dynamic(() => import('./lamp').then(({ Lamp }) => Lamp))
const Alias = dynamic(() => import('./lamp').then(({ Lamp: L }) => ({ default: L })))
const Direct = defer(() => import('./lamp'))
const Namespace = React.lazy(() => import('./lamp'))
const Named = defer(() => import('./lamp').then(m => ({ default: m.Lamp })))
const Options = dynamic({ loader: () => import('./lamp') })
const Other = dynamic(() => import('./lamp').then(m => m.Shade))
function lazy(load) { return load }
const Fake = lazy(() => import('./lamp'))
let Mutable = dynamic(() => import('./lamp').then(m => m.Lamp))
Mutable = Fake
const Choice = dynamic(() => flag ? import('./lamp') : import('./wrapper'))
const Unknown = defer(resolveLoader)

export function View() {
  const Inside = dynamic(() => import('./lamp').then(m => m.Lamp))
  return <>
    <Async />
    <Block />
    <Local />
    <Pick />
    <Alias />
    <Direct />
    <Namespace />
    <Named />
    <Options />
    <Other />
    <Inside />
    <Wrapped />
    <Relay />
    <Fake /><Mutable /><Choice /><Unknown />
  </>
}

function Shadow(Async) { return <Async /> }
