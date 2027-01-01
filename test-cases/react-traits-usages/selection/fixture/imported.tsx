import { lazy } from 'react'
import { load } from './resolved'
const Imported = lazy(load)
export function View() { return <Imported /> }
