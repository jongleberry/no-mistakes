output "hidden" { value = aws_sqs_queue.mail.id }
resource "aws_sqs_queue" "hidden" {}
