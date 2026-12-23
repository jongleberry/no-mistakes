SELECT id FROM jobs WHERE email IS NULL OR email = $1;
