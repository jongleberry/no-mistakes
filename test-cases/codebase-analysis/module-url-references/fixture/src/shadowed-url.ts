class URL {
  constructor(readonly name: string, readonly page: string) {}
}

export const logo = new URL("./logo.svg", import.meta.url);
