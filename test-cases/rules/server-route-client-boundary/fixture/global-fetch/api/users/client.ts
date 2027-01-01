const origin = 'https://example.test';
const endpoint = `${origin}/users`;
const alias = endpoint;

export const load = () => fetch(alias);
export const save = () => fetch('https://example.test/users', { method: 'POST' });
export const remove = () => globalThis.fetch(endpoint, { method: 'DELETE' });

fetch('data:text/plain,ok');
fetch('/users');
fetch('//example.test/users');
export const dynamic = (url: string) => fetch(url);
export const unknown = (host: string) => fetch(`https://${host}/users`);
export const shadow = (fetch: Function) => fetch(endpoint);
export const local = (globalThis: any) => globalThis.fetch(endpoint);
export const override = (endpoint: string) => fetch(endpoint);

export function localFunction() {
  function fetch(url: string) {
    return url;
  }
  return fetch(endpoint);
}
