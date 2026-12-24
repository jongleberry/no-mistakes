export class Header {
  logo(): string {
    return new URL("./logo.svg", import.meta.url).href;
  }
}
