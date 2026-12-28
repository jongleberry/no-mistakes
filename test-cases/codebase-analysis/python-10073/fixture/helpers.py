def stub(receiver):
    receiver.setattr("shop.pricing.price", lambda: 2)


def forward(fixture):
    alias = fixture
    stub(receiver=alias)
