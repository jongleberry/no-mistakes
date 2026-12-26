import ActionButton from "./action-button";

export const rawAll = import.meta.glob("**/*.tsx", { query: "?raw" });

export function App() {
  return <ActionButton>Save</ActionButton>;
}
