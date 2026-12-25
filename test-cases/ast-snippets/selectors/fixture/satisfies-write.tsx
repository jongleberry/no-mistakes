const WRITTEN = { save: "satisfies-written", other: "satisfies-other" };
(WRITTEN satisfies Record<string, string>).save = "other";

const READ_ONLY = { save: "satisfies-kept" };
const read = (READ_ONLY satisfies Record<string, string>).save;

const ASSIGNED = { save: "satisfies-assigned" };
Object.assign(ASSIGNED satisfies Record<string, string>, window.extra);

const ASSIGNED_SOURCE = { save: "satisfies-source" };
Object.assign({}, ASSIGNED_SOURCE satisfies Record<string, string>);

export function Page({ flag }: { flag: string }) {
  return (
    <div
      data-written={WRITTEN.save}
      data-written-any={WRITTEN[flag]}
      data-kept={READ_ONLY.save}
      data-read={read}
      data-assigned={ASSIGNED.save}
      data-source={ASSIGNED_SOURCE.save}
    />
  );
}
