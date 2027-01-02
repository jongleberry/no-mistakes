const origin = 'https://api.example.com';

// Reported calls
export const directUrl = () => fetch(new URL('https://api.example.com/users'));
export const directRequest = () => fetch(new Request('https://api.example.com/users'));
export const globalThisUrl = () =>
  globalThis.fetch(new globalThis.URL('https://api.example.com/users'));
export const globalThisRequest = () =>
  globalThis.fetch(new globalThis.Request('https://api.example.com/users', { method: 'POST' }));
export const urlAbsoluteIgnoresBase = (base: string) =>
  fetch(new URL('https://api.example.com/users', base));
export const urlRelativeLiteralBase = () => fetch(new URL('/users', 'https://api.example.com'));
export const urlTemplateWithOrigin = (id: string) => fetch(new URL(`/users/${id}`, origin));
export const urlConcatWithOrigin = (id: string) => fetch(new URL('users/' + id, origin));
export const urlRelativeSegment = () => fetch(new URL('users', origin));
export const urlEmptyWithOrigin = () => fetch(new URL('', origin));
export const urlNestedBase = () => fetch(new URL('/users', new URL('https://api.example.com')));
export const requestFromUrl = () => fetch(new Request(new URL('https://api.example.com/users')));
export const requestFromRelativeUrl = () => fetch(new Request(new URL('/users', origin)));
export const requestFromRequest = () =>
  fetch(new Request(new Request('https://api.example.com/users')));

const userUrl = new URL('https://api.example.com/users');
export const boundUrl = () => fetch(userUrl);
const userReq = new Request('https://api.example.com/users');
export const boundReq = () => fetch(userReq);
const apiBase = new URL('https://api.example.com');
export const boundBase = () => fetch(new URL('/users', apiBase));
const urlAlias = userUrl;
export const aliasedUrl = () => fetch(urlAlias);
const relPath = '/users';
export const boundRelativePath = () => fetch(new URL(relPath, origin));

// Quiet calls
export const unknownBase = (base: string) => fetch(new URL('/users', base));
export const dynamicBase = (getBase: () => string) => fetch(new URL('/users', getBase()));
export const nonHttpBase = () => fetch(new URL('/users', 'data:text/plain,ok'));
export const nonHttpInputIgnoresBase = () => fetch(new URL('data:text/plain,ok', origin));
export const dynamicInputWithBase = (path: string) => fetch(new URL(path, origin));
export const ambiguousSchemeWithBase = (suffix: string) => fetch(new URL(`foo${suffix}`, origin));
export const dynamicCallWithBase = (getPath: () => string) => fetch(new URL(getPath(), origin));
export const relativeRequest = () => fetch(new Request('/users'));
export const nonHttpRequest = () => fetch(new Request('data:text/plain,ok'));
export const requestWithUnknownBase = (base: string) => fetch(new Request(new URL('/users', base)));
export const urlFromRequest = () => fetch(new URL(userReq as unknown as string, origin));

export const shadowUrlParam = (URL: typeof globalThis.URL) =>
  fetch(new URL('https://api.example.com/users'));
export const shadowRequestParam = (Request: typeof globalThis.Request) =>
  fetch(new Request('https://api.example.com/users'));

export function localUrlClass() {
  class URL {
    constructor(public href: string) {}
  }
  return fetch(new URL('https://api.example.com/users') as unknown as string);
}

export function localRequestClass() {
  class Request {
    constructor(public url: string) {}
  }
  return fetch(new Request('https://api.example.com/users') as unknown as string);
}

export const shadowGlobalThisUrl = (globalThis: any) =>
  fetch(new globalThis.URL('https://api.example.com/users'));
export const shadowGlobalThisRequest = (globalThis: any) =>
  fetch(new globalThis.Request('https://api.example.com/users'));

export const mutatedProtocol = () => {
  const target = new URL('https://api.example.com/users');
  target.protocol = 'ftp:';
  return fetch(target);
};

export const mutatedHref = () => {
  const target = new URL('https://api.example.com/users');
  target.href = 'data:text/plain,ok';
  return fetch(target);
};

export const spreadArgs = (args: unknown[]) => fetch(new URL(...(args as [string])));
