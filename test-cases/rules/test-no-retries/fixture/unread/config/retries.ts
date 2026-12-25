// The first factory passes 0, which says nothing about other calls of `make`.
export const local = () => make(0);
export const make = (retries: number) => ({ retries });
