const origin = 'https://example.test';
const endpoint = `${origin}/users`;
const alias = endpoint;

export const load = () => fetch(alias);
export const save = () => fetch('https://example.test/users', { method: 'POST' });
export const remove = () => globalThis.fetch(endpoint, { method: 'DELETE' });
export const byId = (id: string) => fetch(`https://example.test/users/${id}`);
export const search = (page: number) => fetch(`https://example.test/users?page=${page}`);
export const originPath = (id: string) => fetch(`${origin}/users/${id}`);
export const originQuery = (role: string) => fetch(`${origin}/users?role=${role}`);
export const templateAlias = (id: string) => {
  const url = `${origin}/users/${id}`;
  return fetch(url);
};
export const concatLiteral = (id: string) => fetch('https://example.test/users/' + id);
export const concatOrigin = (id: string) => fetch(origin + '/users/' + id);
export const concatAlias = (id: string) => {
  const url = 'http://example.test/users/' + id;
  return globalThis.fetch(url);
};
export const dynamicHost = (host: string) => fetch(`https://${host}/users`);
export const mixedCase = (host: string) => fetch(`Http://${host}/users`);
export const upperCase = (id: string) => fetch(`HTTPS://example.test/users/${id}`);

fetch('data:text/plain,ok');
fetch('/users');
export const relativeTemplate = (id: string) => fetch(`/users/${id}`);
export const relativeConcat = (id: string) => fetch('/users/' + id);
fetch('//example.test/users');
export const dynamic = (url: string) => fetch(url);
export const dynamicCall = (getUrl: () => string) => fetch(getUrl());
export const unknownScheme = (scheme: string) => fetch(`${scheme}://example.test/users`);
export const unknownPrefix = (base: string) => fetch(base + '/users');
export const shadow = (fetch: Function) => fetch(endpoint);
export const local = (globalThis: any) => globalThis.fetch(endpoint);
export const override = (endpoint: string) => fetch(endpoint);

export const shadowOrigin = (base: string) => {
  const origin = base;
  return fetch(`${origin}/users`);
};

export const mutableUrl = (fallback: string) => {
  let url = 'https://example.test/users';
  url = fallback;
  return fetch(url);
};

export const reassignedConst = (fallback: string) => {
  const url = 'https://example.test/users';
  // @ts-expect-error synthetic reassigned constant
  url = fallback;
  return fetch(url);
};

export const cyclicAlias = () => {
  const a: string = b;
  const b: string = a;
  return fetch(a);
};

export function localFunction() {
  function fetch(url: string) {
    return url;
  }
  return fetch(endpoint);
}

export function localReassignedFetch(custom: typeof fetch) {
  let fetch = custom;
  fetch = custom;
  return fetch('https://example.test/users');
}
