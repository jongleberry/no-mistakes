import boto3.session
import boto3.session as bs
from boto3 import session


def qualified_scans():
    boto3.session.Session().resource("dynamodb").Table("orders").scan()
    bs.Session().client("dynamodb").scan(TableName="orders")
    session.Session().resource("dynamodb").Table("orders").scan()


def shadowed(boto3):
    boto3.session.Session().resource("dynamodb").Table("orders").scan()
    bs.client("dynamodb").scan()
