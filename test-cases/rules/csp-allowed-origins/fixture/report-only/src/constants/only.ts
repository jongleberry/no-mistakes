const reportOnly = "default-src 'self'; img-src https://next.example.com";

export const headers = [{ key: "Content-Security-Policy-Report-Only", value: reportOnly }];
