import requests

requests.get("/django/plain/12345678-1234-ABCD-9876-123456789ABC/edit")
requests.get("/flask/plain/not-a-uuid/edit")
requests.get("/django/prefix/v-12345678-1234-ABCD-9876-123456789ABC")
requests.get("/django/suffix/12345678-1234-ABCD-9876-123456789ABC.json/edit")
requests.get("/flask/suffix/12345678-1234-ABCD-9876-123456789ABC.txt/edit")
