//! Bounded local-only evidence, explicitly selected outside ordinary tests.
crate::test_support::retained_registry::define_simple_probe! {
    country = "GR",
    env = "GR_RUN_DIR",
    id = GrBusinessId,
    client = GrRegistryClient,
    facade = with_test_greek
}
