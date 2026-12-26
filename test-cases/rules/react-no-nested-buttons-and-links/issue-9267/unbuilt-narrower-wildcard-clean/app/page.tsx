import OkButton from "../src/gen/ok-button";
import IconButton from "../src/icons/icon-button";
import UnrelatedButton from "../src/unrelated-button";

export function App() {
  return (
    <div>
      <OkButton>Ok</OkButton>
      <IconButton>Icon</IconButton>
      <UnrelatedButton>Unrelated</UnrelatedButton>
    </div>
  );
}
