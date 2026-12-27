import { ids as defaults, ids as controls } from "./ids";

function customize(ids: { save: string }) {
  ids.save = "submit";
}

export default function Page() {
  customize(defaults);
  return (
    <>
      <button data-testid={controls.save}>Submit</button>
      <button data-testid="save">Save</button>
    </>
  );
}
