import boto3

client = boto3.client("dynamodb")
client.scan(TableName="orders")
