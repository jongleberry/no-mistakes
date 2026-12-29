export function orders() {
  return window?.fetch("https://outside.example/orders");
}

export const local = () => globalThis?.fetch("/orders");

export function read(cache?: { fetch(key: string): string }) {
  return cache?.fetch("https://outside.example/key");
}
