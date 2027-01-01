import fetch from 'node-fetch';

fetch('/users');
export const load = (url: string) => fetch(url);
