import { getAccount } from "../http";

export function BarrelAccountCard() {
  void getAccount();
  return <section>BarrelAccountCard</section>;
}
