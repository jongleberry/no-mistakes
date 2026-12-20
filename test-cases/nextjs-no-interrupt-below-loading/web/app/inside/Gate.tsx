import {notFound} from 'next/navigation';
export function Gate() { notFound(); }
export function Safe() { return null; }
