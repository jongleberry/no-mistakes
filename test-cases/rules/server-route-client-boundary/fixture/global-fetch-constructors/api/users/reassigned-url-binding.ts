declare const customUrl: typeof URL;
URL = customUrl;

export const loadUrl = () => fetch(new URL('https://api.example.com/users'));
