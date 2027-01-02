declare const customUrl: typeof URL;
globalThis.URL = customUrl;

export const loadUrl = () => fetch(new URL('https://api.example.com/users'));
export const loadPlain = () => fetch('https://api.example.com/users');
