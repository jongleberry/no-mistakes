import * as accountApi from "../http/account";

export function NamespaceCard() {
  void accountApi.getPreferences();
  return <section>NamespaceCard</section>;
}
