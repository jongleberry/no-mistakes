import CleanButton from "./other/clean-button";
import ActionButton from "./pages/action.client";

export function App() {
  return (
    <div>
      <ActionButton>Save</ActionButton>
      <CleanButton>Clean</CleanButton>
    </div>
  );
}
