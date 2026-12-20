import {permanentRedirect} from 'next/navigation';
export function authenticate() { permanentRedirect('/login'); }
export function safe() { return null; }
