package records

import (
	"database/sql"
	ddb "github.com/aws/aws-sdk-go-v2/service/dynamodb"
)

func mixed(db *sql.DB, rows *sql.Rows, query string, id int, a, b *string, client *ddb.Client) {
	db.Query(query, id)
	rows.Scan(a, b)
	client.Query(ctx, &ddb.QueryInput{})
	local := ddb.NewFromConfig(cfg)
	local.Scan(ctx, input)
}
