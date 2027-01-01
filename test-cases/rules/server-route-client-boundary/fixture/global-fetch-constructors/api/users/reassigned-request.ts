declare const customRequest: typeof Request;
globalThis['Request'] = customRequest;

export const loadReq = () => fetch(new Request('https://api.example.com/users'));
export const loadPlain = () => fetch('https://api.example.com/users');
