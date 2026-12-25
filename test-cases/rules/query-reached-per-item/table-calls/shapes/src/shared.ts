type Load = (id: string) => unknown;

export const shared: Record<string, Load> = { item: (id) => id };
export const kept: Record<string, Load> = { item: (id) => id };
