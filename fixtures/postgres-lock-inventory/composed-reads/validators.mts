export function numeric(s: string) {
  return /^\d+$/.test(s);
}

export function alphabetic(s: string) {
  return /^[a-z]+$/i.test(s);
}
