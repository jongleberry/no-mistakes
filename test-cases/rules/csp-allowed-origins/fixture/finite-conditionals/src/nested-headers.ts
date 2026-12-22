const region = location.hash ? "us" : location.search ? "eu" : "ap";
const apiHost = `https://${region}.api.example`;
export const policy = `connect-src https://us.api.example https://eu.api.example https://ap.api.example; img-src ${apiHost}`;
