import { lazy } from 'react'
export default lazy(() => flag ? import('./lamp') : import('./other'))
