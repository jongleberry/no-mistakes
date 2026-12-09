import { getPreferences } from "../http";

export function BarrelPreferencesCard() {
  void getPreferences();
  return <section>BarrelPreferencesCard</section>;
}
