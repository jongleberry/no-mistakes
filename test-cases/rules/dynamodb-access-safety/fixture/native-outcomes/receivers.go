package delivery

import (
	"context"
	"example.org/dispatch/service"
	db "github.com/aws/aws-sdk-go-v2/service/dynamodb"
)

type repository struct{ client *db.Client }
type embeddedStore struct{ *db.Client }
type reader interface {
	GetItem(context.Context, *db.GetItemInput, ...func(*db.Options)) (*db.GetItemOutput, error)
}
type clientAlias = db.Client
type embeddedAlias struct{ *clientAlias }

func read(ctx context.Context, direct *db.Client, repo repository, embedded embeddedStore,
	api reader, remote service.DynamoClient, alias *clientAlias, makeClient func() *db.Client,
	promoted embeddedAlias, input *db.GetItemInput) {
	direct.GetItem(ctx, input)
	repo.client.GetItem(ctx, input)
	embedded.GetItem(ctx, input)
	api.GetItem(ctx, input)
	remote.GetItem(ctx, input)
	alias.GetItem(ctx, input)
	built := makeClient()
	built.GetItem(ctx, input)
	promoted.GetItem(ctx, input)
	remote.Query(ctx, &db.QueryInput{})
	remote.Scan(ctx, &db.ScanInput{})
	embedded.Query(ctx, &db.QueryInput{})
	embedded.Scan(ctx, &db.ScanInput{})
	remote.PutItem(ctx, &db.PutItemInput{})
	embedded.BatchWriteItem(ctx, &db.BatchWriteItemInput{})
}
