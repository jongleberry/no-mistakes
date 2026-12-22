impl ClientSlot {
    pub(in crate::ts) const fn unrelated() -> Self {
        Self {
            state: ClientValue::Unrelated,
            wrapper: None,
            binding: None,
        }
    }

    pub(in crate::ts) const fn unproven() -> Self {
        Self {
            state: ClientValue::Unproven,
            wrapper: None,
            binding: None,
        }
    }

    pub(in crate::ts) const fn sdk_client() -> Self {
        Self {
            state: ClientValue::Client,
            wrapper: None,
            binding: None,
        }
    }

    pub(in crate::ts) fn wrapper(name: String) -> Self {
        Self {
            state: ClientValue::Client,
            wrapper: Some(name),
            binding: None,
        }
    }

    pub(in crate::ts) fn maybe_with_wrapper(wrapper: Option<String>) -> Self {
        Self {
            state: ClientValue::MaybeClient,
            wrapper,
            binding: None,
        }
    }

    pub(in crate::ts) fn client_with_wrapper(wrapper: Option<String>) -> Self {
        Self {
            state: ClientValue::Client,
            wrapper,
            binding: None,
        }
    }

    pub(in crate::ts) fn with_binding(mut self, binding: u32) -> Self {
        self.binding = Some(binding);
        self
    }

    pub(in crate::ts) fn non_null(mut self) -> Self {
        if self.state == ClientValue::MaybeClient {
            self.state = ClientValue::Client;
        }
        self
    }

    pub(in crate::ts) fn narrow_defined(&mut self) {
        if self.state == ClientValue::MaybeClient {
            self.state = ClientValue::Client;
        }
    }

    pub(in crate::ts) fn downgrade_optional(mut self, optional: bool) -> Self {
        if optional && self.state == ClientValue::Client {
            self.state = ClientValue::MaybeClient;
        }
        self
    }

    pub(in crate::ts) fn join(self, other: &Self) -> Self {
        use ClientValue::{Client, MaybeClient, Unproven, Unrelated};
        let state = match (self.state, other.state) {
            (Client, Client) => Client,
            (Client | MaybeClient, Client | MaybeClient) => MaybeClient,
            (Unrelated, Unrelated) => Unrelated,
            _ => Unproven,
        };
        let wrapper = (self.wrapper == other.wrapper)
            .then_some(self.wrapper)
            .flatten();
        let binding = (self.binding == other.binding)
            .then_some(self.binding)
            .flatten();
        Self {
            state,
            wrapper,
            binding,
        }
    }

    pub(in crate::ts) fn coalesce(self, right: Self) -> Self {
        use ClientValue::{Client, MaybeClient, Unrelated};
        match (self.state, right.state) {
            (Client, _) => self,
            (MaybeClient, Client) => Self {
                state: Client,
                wrapper: (self.wrapper == right.wrapper)
                    .then_some(self.wrapper)
                    .flatten(),
                binding: None,
            },
            (MaybeClient, MaybeClient) => Self {
                state: MaybeClient,
                wrapper: (self.wrapper == right.wrapper)
                    .then_some(self.wrapper)
                    .flatten(),
                binding: None,
            },
            (Unrelated, Unrelated) => Self::unrelated(),
            _ => Self::unproven(),
        }
    }
}
