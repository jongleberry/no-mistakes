export type RestrictedJsxAttributeValue = string | number | boolean | null;
export interface RestrictedJsxElementSelector {
  element: string;
  source?: never;
  imported?: never;
}
export interface RestrictedJsxImportSelector {
  source: string;
  imported: string;
  element?: never;
}
export type RestrictedJsxSelector = RestrictedJsxElementSelector | RestrictedJsxImportSelector;
export interface RestrictedJsxForbidCondition {
  attribute?: never;
  value?: never;
  requiredProp?: never;
  reportSpread?: never;
  message: string;
}
export interface RestrictedJsxAttributeCondition {
  attribute: string;
  value: RestrictedJsxAttributeValue;
  requiredProp?: never;
  reportSpread?: never;
  message: string;
}
export interface RestrictedJsxRequiredPropCondition {
  requiredProp: string;
  reportSpread?: boolean;
  attribute?: never;
  value?: never;
  message: string;
}
export type RestrictedJsxTarget = RestrictedJsxSelector &
  (
    | RestrictedJsxForbidCondition
    | RestrictedJsxAttributeCondition
    | RestrictedJsxRequiredPropCondition
  );
export interface RestrictedJsxOptions {
  targets: RestrictedJsxTarget[];
}
