import CleanButton from "../src/clean-button";
import ExtCleanButton from "../src/ext/ext-clean-button";
import IconButton from "../src/icons/icon-button";
import PrimaryButton from "../src/primary-button";

export function App() {
  return (
    <div>
      <IconButton>Icon</IconButton>
      <PrimaryButton>Primary</PrimaryButton>
      <CleanButton>Clean</CleanButton>
      <ExtCleanButton>Ext Clean</ExtCleanButton>
    </div>
  );
}
