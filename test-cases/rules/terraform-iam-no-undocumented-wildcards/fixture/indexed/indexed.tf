data "aws_iam_policy_document" "counted" {
  count = var.enabled ? 1 : 0
  statement {
    actions   = ["s3:GetObject"]
    resources = ["arn:aws:s3:::example.invalid/receipts/current.json"]
  }
}

data "aws_iam_policy_document" "keyed" {
  for_each = var.buckets
  statement {
    actions   = ["s3:GetObject"]
    resources = ["*"]
  }
}

resource "aws_iam_policy" "counted" {
  policy = data.aws_iam_policy_document.counted[0].json
}

resource "aws_iam_policy" "keyed" {
  for_each = var.buckets
  policy   = data.aws_iam_policy_document.keyed[each.key].minified_json
}

resource "aws_iam_policy" "absent" {
  policy = data.aws_iam_policy_document.absent[0].json
}

resource "aws_iam_policy" "other_attribute" {
  policy = data.aws_iam_policy_document.counted[0].id
}

resource "aws_iam_policy" "every_instance" {
  policy = data.aws_iam_policy_document.counted[*].json
}

resource "aws_iam_policy" "two_indexes" {
  policy = data.aws_iam_policy_document.counted[0][0].json
}
