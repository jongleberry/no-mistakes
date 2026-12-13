export const magnitude = (x: number) => x < 0 ? -x : x;
export const clamp = (x: number) => x < 0 ? 0 : x > 10 ? 10 : x;
