export const logo = (): string => {
  return href();

  function href(): string {
    return new URL("./logo.svg", import.meta.url).href;
  }
};
