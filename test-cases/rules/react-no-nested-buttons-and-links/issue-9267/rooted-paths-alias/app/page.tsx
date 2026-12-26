import AliasNamedCleanButton from "../src/@/controls/alias-named-clean-button";
import CleanButton from "../src/other/clean-button";
import KitButton from "../src/ui-kit/controls/kit-button";

export function App() {
  return (
    <div>
      <KitButton>Kit</KitButton>
      <CleanButton>Clean</CleanButton>
      <AliasNamedCleanButton>Alias Named</AliasNamedCleanButton>
    </div>
  );
}
