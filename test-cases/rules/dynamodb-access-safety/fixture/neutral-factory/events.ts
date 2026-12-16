export function channel() { return { send(value) { console.log(value); } }; }
export function message() { return "ready"; }
