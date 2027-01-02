import { MissingCard } from "./missing";

declare const shortProps: object;
declare const primarySectionAlpha: object;
declare const primarySectionBeta: object;
declare const defaultSharedFallbackOptions: object;
declare const secondarySectionOptions: object;
declare const workspaceThemeConfiguration: object;
declare function transform(props: object): object;
declare function buildSharedWorkspaceButtonAttributes(section: object, fallback: object): object;
declare function buildWorkspaceSpreadAttributes(
  section: object,
  theme: object,
  fallback: object,
): object;
declare function buildLocalizedSpreadAttributes(label: string): object;

const ActionButton = (props: object) => <button {...props} />;
const OpaqueBox = (props: object) => <button {...transform(props)} />;

export const spreads = (
  <>
    <ActionButton {...shortProps} />
    <ActionButton
      {...buildWorkspaceSpreadAttributes(
        primarySectionAlpha,
        workspaceThemeConfiguration,
        secondarySectionOptions,
      )}
    />
    <MissingCard
      {...buildWorkspaceSpreadAttributes(
        primarySectionAlpha,
        workspaceThemeConfiguration,
        secondarySectionOptions,
      )}
    />
    <OpaqueBox
      {...buildWorkspaceSpreadAttributes(
        primarySectionAlpha,
        workspaceThemeConfiguration,
        secondarySectionOptions,
      )}
    />
    <ActionButton {...buildLocalizedSpreadAttributes("workspace café日本語🚀 résumé preview fallback 日本語🚀 props")} />
    <ActionButton {...buildSharedWorkspaceButtonAttributes(primarySectionAlpha, defaultSharedFallbackOptions)} /> <ActionButton {...buildSharedWorkspaceButtonAttributes(primarySectionBeta, defaultSharedFallbackOptions)} />
    <ActionButton {...{ "data-testid": "legacy-save" }} />
    {/* no-mistakes-disable-next-line playwright-consistent-component-attribute */}
    <ActionButton
      {...buildWorkspaceSpreadAttributes(
        primarySectionBeta,
        workspaceThemeConfiguration,
        secondarySectionOptions,
      )}
    />
  </>
);
