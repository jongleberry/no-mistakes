import BothCjsButton from "../packages/both/src/cjs/cjs-button";
import BothEsmButton from "../packages/both/src/esm/esm-button";
import CjsButton from "../packages/ui/src/cjs/cjs-button";
import EsmButton from "../packages/ui/src/esm/esm-button";

export function App() {
  return (
    <div>
      <CjsButton>CJS</CjsButton>
      <EsmButton>ESM</EsmButton>
      <BothCjsButton>Both CJS</BothCjsButton>
      <BothEsmButton>Both ESM</BothEsmButton>
    </div>
  );
}
