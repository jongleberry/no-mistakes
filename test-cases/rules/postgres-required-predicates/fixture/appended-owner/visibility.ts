import { sql } from '@example/db'

export function visible() {
  return sql`(s.kind = 'global' OR EXISTS (
    SELECT 1 FROM topics owner WHERE owner.id = s.topic_id
      AND owner.deleted_at IS NULL AND owner.merged_into_topic_id IS NULL
  ))`
}

export function bypass() {
  return sql`(s.kind = 'local' OR EXISTS (
    SELECT 1 FROM topics owner WHERE owner.id = s.topic_id
      AND owner.deleted_at IS NULL AND owner.merged_into_topic_id IS NULL
  ))`
}
