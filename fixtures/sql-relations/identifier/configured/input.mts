import sql from 'sql-template-strings'
import {pick} from './helpers.mts'
sql`SELECT * FROM `.append(pick(null, config.source))
