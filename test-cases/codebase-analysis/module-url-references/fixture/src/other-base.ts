const moduleUrl = import.meta.url;

export const pageLogo = new URL("./logo.svg", document.baseURI).href;
export const moduleLogo = new URL("./logo.svg", moduleUrl).href;
