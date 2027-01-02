export function HEAD() { return new Response(); }
declare const id: string;
fetch(`/check/${id}`, { method: "HEAD" });
