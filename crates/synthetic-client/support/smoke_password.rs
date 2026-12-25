// Included only by the smoke binary and the synthetic integration tests.
impl Fixture {
    pub(super) fn password(&self) -> Option<zeroize::Zeroizing<Vec<u8>>> {
        const LIMIT: usize = 1025;
        let mut bytes = zeroize::Zeroizing::new(Vec::with_capacity(LIMIT + 1));
        read_into(&self.0, "password", LIMIT, &mut bytes)?;
        Some(bytes)
    }
}
