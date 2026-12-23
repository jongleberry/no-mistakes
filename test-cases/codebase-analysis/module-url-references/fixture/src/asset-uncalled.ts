function legacyLogo(): string {
  return new URL("./logo.svg", import.meta.url).href;
}

export const label = "Gallery";
