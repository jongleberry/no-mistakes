import type { Response } from "express";

export function enforcedFirst(res: Response) {
  res
    .set("Content-Security-Policy", "default-src 'self'; img-src https://cdn.example.com")
    .set("Content-Security-Policy-Report-Only", "default-src 'self'; img-src https://next.example.com");
}

export function reportOnlyFirst(res: Response) {
  res
    .set("Content-Security-Policy-Report-Only", "default-src 'self'; img-src https://next.example.com")
    .set("Content-Security-Policy", "default-src 'self'; img-src https://cdn.example.com");
}
