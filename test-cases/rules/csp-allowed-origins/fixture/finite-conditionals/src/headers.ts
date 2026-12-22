const host = location.hash ? "https://a.example" : "https://b.example";
export const policy = `connect-src https://a.example https://b.example; img-src ${host}`;
