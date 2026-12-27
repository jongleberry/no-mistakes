def stub(receiver):
    receiver.setattr("shop.pricing.price", lambda: 2)


def forward(fixture):
    stub(receiver=fixture)
