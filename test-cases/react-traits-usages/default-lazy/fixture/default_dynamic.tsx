import dynamic from 'next/dynamic'
export default dynamic(() => import('./lamp').then(m => m.Shade))
