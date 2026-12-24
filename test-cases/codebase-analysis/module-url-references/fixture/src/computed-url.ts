export const icon = (name: string): string => new URL(`./icons/${name}.svg`, import.meta.url).href;
