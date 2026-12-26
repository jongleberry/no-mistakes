import CleanButton from "../src/clean-button";
import PluginButton from "../src/plugins/plugin-button";

export function App() {
  return (
    <div>
      <PluginButton>Plugin</PluginButton>
      <CleanButton>Clean</CleanButton>
    </div>
  );
}
