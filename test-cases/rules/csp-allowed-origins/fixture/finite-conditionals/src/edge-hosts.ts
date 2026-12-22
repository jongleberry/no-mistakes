export const GOOD = location.hash ? "https://a.example" : "https://b.example";
export const BAD_URL = location.hash ? "https://a.example" : "https://:bad";
export const REL = location.hash ? "/api" : "./local";
export const IMPORTED_POLICY = "connect-src https://a.example https://b.example";
