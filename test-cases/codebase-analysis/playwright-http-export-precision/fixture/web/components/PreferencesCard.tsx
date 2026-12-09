import { getPreferences } from "../http/account";

export function PreferencesCard() {
  void getPreferences();
  return <section>PreferencesCard</section>;
}
