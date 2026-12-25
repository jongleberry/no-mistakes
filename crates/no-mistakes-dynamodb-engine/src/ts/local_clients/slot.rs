impl ClientSlot {
    pub(in crate::ts) const fn unrelated() -> Self {
        Self {
            state: ClientValue::Unrelated,
            promised: false,
            wrapper: None,
            binding: None,
        }
    }

    pub(in crate::ts) const fn unproven() -> Self {
        Self {
            state: ClientValue::Unproven,
            promised: false,
            wrapper: None,
            binding: None,
        }
    }

    pub(in crate::ts) const fn sdk_client() -> Self {
        Self {
            state: ClientValue::Client,
            promised: false,
            wrapper: None,
            binding: None,
        }
    }

    pub(in crate::ts) fn wrapper(name: String) -> Self {
        Self {
            state: ClientValue::Client,
            promised: false,
            wrapper: Some(name),
            binding: None,
        }
    }

    pub(in crate::ts) fn maybe_with_wrapper(wrapper: Option<String>) -> Self {
        Self {
            state: ClientValue::MaybeClient,
            promised: false,
            wrapper,
            binding: None,
        }
    }

    pub(in crate::ts) fn maybe_with(wrapper: Option<String>, promised: bool) -> Self {
        Self {
            state: ClientValue::MaybeClient,
            promised,
            wrapper,
            binding: None,
        }
    }

    pub(in crate::ts) fn client_with(wrapper: Option<String>, promised: bool) -> Self {
        Self {
            state: ClientValue::Client,
            promised,
            wrapper,
            binding: None,
        }
    }

    pub(in crate::ts) fn with_binding(mut self, binding: u32) -> Self {
        self.binding = Some(binding);
        self
    }

    pub(in crate::ts) fn promise_of(self) -> Self {
        match self.state {
            ClientValue::Client => Self {
                state: ClientValue::Client,
                promised: true,
                wrapper: self.wrapper,
                binding: None,
            },
            ClientValue::Unrelated => Self::unrelated(),
            ClientValue::MaybeClient | ClientValue::Unproven => Self::unproven(),
        }
    }

    pub(in crate::ts) fn awaited(self) -> Self {
        match self.state {
            ClientValue::Client | ClientValue::MaybeClient => Self {
                state: self.state,
                promised: false,
                wrapper: self.wrapper,
                binding: None,
            },
            ClientValue::Unrelated => Self::unrelated(),
            ClientValue::Unproven => Self::unproven(),
        }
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
        let (state, promised) = match (self.state, other.state) {
            (Client, Client) if self.promised == other.promised => (Client, self.promised),
            (Client | MaybeClient, Client | MaybeClient) if self.promised == other.promised => {
                (MaybeClient, self.promised)
            }
            (Unrelated, Unrelated) => (Unrelated, false),
            _ => (Unproven, false),
        };
        let wrapper = (self.wrapper == other.wrapper)
            .then_some(self.wrapper)
            .flatten();
        let binding = (self.binding == other.binding)
            .then_some(self.binding)
            .flatten();
        Self {
            state,
            promised,
            wrapper,
            binding,
        }
    }

    pub(in crate::ts) fn coalesce(self, right: Self) -> Self {
        use ClientValue::{Client, MaybeClient, Unrelated};
        match (self.state, right.state) {
            (Client, _) => self,
            (MaybeClient, Client) if self.promised == right.promised => Self {
                state: Client,
                promised: self.promised,
                wrapper: (self.wrapper == right.wrapper)
                    .then_some(self.wrapper)
                    .flatten(),
                binding: None,
            },
            (MaybeClient, MaybeClient) if self.promised == right.promised => Self {
                state: MaybeClient,
                promised: self.promised,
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
