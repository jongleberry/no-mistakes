import SubmitButton from "../packages/forms/src/submit-button";
import CleanButton from "../packages/other/src/clean-button";
import ActionButton from "../packages/ui/src/action-button";

export function App() {
  return (
    <div>
      <ActionButton>Save</ActionButton>
      <SubmitButton>Submit</SubmitButton>
      <CleanButton>Clean</CleanButton>
    </div>
  );
}
