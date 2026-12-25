data "aws_iam_policy_document" "receipt_reader" {
  statement {
    actions   = ["s3:GetObject"]
    resources = ["*"]
  }
}
