import { Request, URL } from './custom-ctors';

export const loadUrl = () => fetch(new URL('https://api.example.com/users') as unknown as string);
export const loadReq = () =>
  fetch(new Request('https://api.example.com/users') as unknown as string);
