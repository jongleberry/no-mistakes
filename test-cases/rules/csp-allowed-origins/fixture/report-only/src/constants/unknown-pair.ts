import { NAME } from "@acme/headers";
const policy = "img-src https://next.example.com";
headers.set("Content-Security-Policy", "img-src https://cdn.example.com");
export const pair = [NAME, policy];
