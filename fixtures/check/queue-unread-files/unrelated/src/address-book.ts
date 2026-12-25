import { Address } from "../web/Address";

export class AddressBook {
  private readonly view = Address;

  show(lines: string[]) {
    return this.view({ lines });
  }
}
