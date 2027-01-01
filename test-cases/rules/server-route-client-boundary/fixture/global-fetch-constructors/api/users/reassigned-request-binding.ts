declare const customRequest: typeof Request;
Request = customRequest;

export const loadReq = () => fetch(new Request('https://api.example.com/users'));
