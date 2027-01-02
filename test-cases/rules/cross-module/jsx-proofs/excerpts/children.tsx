declare const row: { label: unknown };
declare const flag: boolean;
declare const items: Array<{ primaryTitle: unknown; secondarySubtitle: unknown }>;
declare const workspaceConfig: object;
declare const primarySection: object;
declare const secondaryFallbackOptions: object;
declare const primarySectionConfig: object;
declare const fallbackSpreadItems: object;
declare const workspaceNavigationSectionAlpha: unknown;
declare const workspaceNavigationSectionBeta: unknown;
declare const defaultFallbackLabelValue: unknown;
declare function buildWorkspaceControlAttributes(a: object, b: object, c: object): object;
declare function buildLongWorkspaceChildSpreadProps(a: object, b: object): object;
declare function formatLocalizedLabel(text: string): unknown;
declare function buildSharedNavigationCaption(section: unknown, fallback: unknown): unknown;

export const examples = (
  <>
    <button>{row.label}</button>
    <a href="/items">
      {items.map((item) => (
        <span className="summary-row">
          {item.primaryTitle} - {item.secondarySubtitle}
        </span>
      ))}
    </a>
    <button>
      {flag
        ? buildSharedNavigationCaption(workspaceNavigationSectionAlpha, defaultFallbackLabelValue)
        : buildSharedNavigationCaption(workspaceNavigationSectionBeta, defaultFallbackLabelValue)}
    </button>
    <button
      {...buildWorkspaceControlAttributes(
        workspaceConfig,
        primarySection,
        secondaryFallbackOptions,
      )}
    />
    <button>{...buildLongWorkspaceChildSpreadProps(primarySectionConfig, fallbackSpreadItems)}</button>
    <button>{formatLocalizedLabel("workspace summary café日本語🚀 résumé preview with fallback 日本語🚀 label")}</button>
    <button>{buildSharedNavigationCaption(workspaceNavigationSectionAlpha, defaultFallbackLabelValue)} {buildSharedNavigationCaption(workspaceNavigationSectionBeta, defaultFallbackLabelValue)}</button>
    <button><a href="/nested">Nested</a></button>
    <button>
      {/* no-mistakes-disable-next-line react-no-nested-buttons-and-links */}
      {items.map((item) => (
        <span>{item.primaryTitle}</span>
      ))}
    </button>
  </>
);
