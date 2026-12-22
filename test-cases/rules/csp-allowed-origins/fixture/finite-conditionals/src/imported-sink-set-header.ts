import { BLOCK_IMG_POLICY } from "./imported-policies";

declare const res: { setHeader(name: string, value: string): void };

res.setHeader("Content-Security-Policy", "connect-src https://allowed.example");
res.setHeader("Content-Security-Policy", BLOCK_IMG_POLICY);
