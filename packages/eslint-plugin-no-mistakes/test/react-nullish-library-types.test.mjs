import { expect, it } from "vitest";
import { compareMarkedSnippets, snapshotDocument } from "./diagnostic-snapshot.mjs";

it("reads props typed through React and TypeScript wrapper types", async () => {
  const cases = compareMarkedSnippets({
    rule: "react-no-nullish-react-node",
    dir: "react-no-nullish-react-node/component-types",
    files: [
      "panel.tsx",
      "forms.tsx",
      "lookalikes.tsx",
      "generic-props.tsx",
      "unread-types.tsx",
      "global-react.tsx",
      "outside-components.tsx",
    ],
  });
  for (const { expected, reported } of cases) expect(reported).toEqual(expected);
  await expect(snapshotDocument(cases)).toMatchFileSnapshot(
    "snapshots/react-nullish-library-types.snap",
  );
}, 30_000);
