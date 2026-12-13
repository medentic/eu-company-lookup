//! Bounded local-only evidence, explicitly selected outside ordinary tests.
crate::test_support::retained_registry::define_simple_probe! {
    country = "BE",
    env = "BE_RUN_DIR",
    id = BeBusinessId,
    client = BeRegistryClient,
    facade = with_test_belgian
}
