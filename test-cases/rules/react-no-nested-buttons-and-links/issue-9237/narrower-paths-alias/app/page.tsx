import WidgetButton from "../packages/acme-forms/widget-button";
import SubmitButton from "../packages/design/forms/submit-button";
import CleanButton from "../packages/other/src/clean-button";
import ActionButton from "../packages/ui/src/action-button";

export function App() {
  return (
    <div>
      <SubmitButton>Submit</SubmitButton>
      <WidgetButton>Widget</WidgetButton>
      <ActionButton>Action</ActionButton>
      <CleanButton>Clean</CleanButton>
    </div>
  );
}
