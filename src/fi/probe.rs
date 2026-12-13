//! Bounded local-only evidence, explicitly selected outside ordinary tests.
crate::test_support::retained_registry::define_simple_probe! {
    country = "FI",
    env = "FI_RUN_DIR",
    id = FiBusinessId,
    client = FiRegistryClient,
    facade = with_test_finnish
}
