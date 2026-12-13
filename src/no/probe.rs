//! Bounded local-only evidence, explicitly selected outside ordinary tests.
crate::test_support::retained_registry::define_simple_probe! {
    country = "NO",
    env = "NO_RUN_DIR",
    id = NoBusinessId,
    client = NoRegistryClient,
    facade = with_test_norwegian
}
