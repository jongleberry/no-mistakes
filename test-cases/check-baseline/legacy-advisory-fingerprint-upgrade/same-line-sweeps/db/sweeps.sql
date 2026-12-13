SELECT id FROM alpha_jobs WHERE updated_at > $1 ORDER BY updated_at LIMIT $2; SELECT id FROM beta_jobs WHERE updated_at > $1 ORDER BY updated_at LIMIT $2;
