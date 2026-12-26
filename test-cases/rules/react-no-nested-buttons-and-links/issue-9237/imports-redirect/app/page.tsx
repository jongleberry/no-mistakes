import BuiltButton from "../packages/built/src/button";
import OtherButton from "../packages/built/src/other-button";
import CompiledButton from "../packages/compiled/src/compiled-button";
import ActionButton from "../packages/ui/src/action-button";
import CleanButton from "./src/clean-button";
import LocalButton from "./src/local/local-button";

export function App() {
  return (
    <div>
      <ActionButton>Action</ActionButton>
      <BuiltButton>Built</BuiltButton>
      <OtherButton>Other</OtherButton>
      <CompiledButton>Compiled</CompiledButton>
      <LocalButton>Local</LocalButton>
      <CleanButton>Clean</CleanButton>
    </div>
  );
}
