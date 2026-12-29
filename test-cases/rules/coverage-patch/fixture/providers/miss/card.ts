function label(parts: TemplateStringsArray, ...values: unknown[]) {
  return { parts, values };
}

export function card(
  enabled: boolean,
  count: number,
) {
  const mode = enabled ? "on" : "off";
  return label`
    State ${mode} count ${count < 0 ? Math.abs(count) : count}
  `;
}
