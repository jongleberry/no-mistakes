import ExtButton from "../packages/ext/src/ext-button";
import UiButton from "../packages/ui/src/button";
import UiLegacyIconButton from "../packages/ui/src/icons-legacy/legacy-button";
import UiIconButton from "../packages/ui/src/icons/icon-button";
import UiOtherButton from "../packages/ui/src/other-button";
import AppButton from "./src/button";
import AppLegacyIconButton from "./src/icons-legacy/legacy-button";
import AppIconButton from "./src/icons/icon-button";
import AppOtherButton from "./src/other-button";

export function App() {
  return (
    <div>
      <UiButton>UI</UiButton>
      <UiIconButton>UI Icon</UiIconButton>
      <UiLegacyIconButton>UI Legacy</UiLegacyIconButton>
      <UiOtherButton>UI Other</UiOtherButton>
      <ExtButton>Ext</ExtButton>
      <AppButton>App</AppButton>
      <AppIconButton>App Icon</AppIconButton>
      <AppLegacyIconButton>App Legacy</AppLegacyIconButton>
      <AppOtherButton>App Other</AppOtherButton>
    </div>
  );
}
