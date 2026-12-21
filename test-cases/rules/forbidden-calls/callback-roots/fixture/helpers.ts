export function request() { fetch("/helper"); }
export function refresh() { fetch("/import"); }
setTimeout(() => fetch("/excluded"), 100);
