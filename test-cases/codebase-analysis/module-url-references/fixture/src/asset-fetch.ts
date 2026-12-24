export const loadLogo = (): Promise<Response> => fetch(new URL("./logo.svg", import.meta.url));
