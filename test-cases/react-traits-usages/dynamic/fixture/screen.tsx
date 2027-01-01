import defer from 'next/dynamic'
import other from './other'

const First = defer(() => import('./panel').then(m => m.Panel))
export const Second = defer(() => import('./panel').then(function (m) { return { default: m.Panel } }))
const Unrelated = other(() => import('./panel').then(m => m.Panel))
const Different = defer(() => import('./panel').then(m => elsewhere.Panel))

export function Screen(props) {
  return <>
    <First compact />
    <Second {...props} />
    <Unrelated />
    <Different />
    <Mutable />
    <Indirect />
    <Foreign />
    <Child />
    <Factory />
  </>
}

let Mutable = defer(() => import('./panel').then(m => m.Panel))
const Indirect = defer(() => import('./panel').then(select))
const Foreign = defer(() => import('./panel').then(m => other.ui.Panel))
const { Child } = other()
const Factory = other.create()
function select(m) { return m.Panel }

function Preview(First) {
  return <First shadowed />
}

function Local() {
  const First = other
  return <First shadowed />
}

function preview(View) { return <View preview /> }
preview(Second)
