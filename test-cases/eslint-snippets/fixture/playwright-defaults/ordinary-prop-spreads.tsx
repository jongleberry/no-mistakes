declare const field: Record<string, unknown>;
declare const props: Record<string, unknown>;
declare const id: string;
declare const key: string;

export function Buttons() {
  return (
    <>
      <button {...props}>Save</button>
      <button {...{ ...field, title: "Save" }}>Save</button>
      <button {...{ [key]: id }}>Save</button>
      <button {...{ ...field, "data-pw": id }}>Save</button>
      <button {...{ ...field, "data-pw": "save" }}>Save</button>
      <button {...{ ...{ "data-pw": id } }}>Save</button>
      <button {...{ ...{ "data-pw": "save" } }}>Save</button>
    </>
  );
}
