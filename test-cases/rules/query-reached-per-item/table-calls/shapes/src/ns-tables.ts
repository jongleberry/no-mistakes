type Load = (id: string) => unknown;
type Table = Record<string, Load>;

export const sameFileLoaders: Table = { item: (id) => id };
export const sameFileClean: Table = { item: (id) => id };
export const crossFileLoaders: Table = { item: (id) => id };
export const crossFileClean: Table = { item: (id) => id };
export const cjsLoaders: Table = { item: (id) => id };
export const cjsClean: Table = { item: (id) => id };
