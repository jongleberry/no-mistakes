export function selected(x: typeof import('./b').run) { return x() }
export function unrelated(x: typeof import('./b').skip) { return x() }
