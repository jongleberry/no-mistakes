import dynamic from 'next/dynamic'
export const Wrapped = dynamic(() => import('./lamp').then(m => m.Lamp))
