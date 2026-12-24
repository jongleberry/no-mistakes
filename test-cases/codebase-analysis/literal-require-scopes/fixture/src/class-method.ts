export class Cart {
  constructor(private readonly items: { cents: number }[]) {}

  total(): number {
    return require("./price").total(this.items);
  }
}
