import { getAccount } from "../http/account";

export function AccountCard() {
  void getAccount();
  return <section>AccountCard</section>;
}
