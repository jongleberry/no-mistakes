export function exportedDigest(alias: "art") {
  return `encode(${alias}.body_hash, 'hex')`;
}

export function exportedAuditDigest(alias: "art", audit: "aud") {
  return `${exportedDigest(alias)} || CASE WHEN ${audit}.state = 'hold' THEN ':held' ELSE '' END`;
}
