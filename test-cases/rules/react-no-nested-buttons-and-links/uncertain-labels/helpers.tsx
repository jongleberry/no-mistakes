export function describe() { return "ready"; }
export function mixed() { return ready ? "yes" : <button />; }
export function mutable() { return "yes"; }
mutable = mixed;
export async function pending() { return "yes"; }
export function* stream() { yield <button />; }
