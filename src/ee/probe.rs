//! Bounded local-only evidence, explicitly selected outside ordinary tests.
crate::test_support::retained_registry::define_simple_probe! {
    country = "EE",
    env = "EE_RUN_DIR",
    id = EeBusinessId,
    client = EeRegistryClient,
    facade = with_test_estonian
}
