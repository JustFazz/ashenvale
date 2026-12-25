//! Shared static game data. Content schemas will be introduced in later gates.

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ContentId(pub u64);

#[cfg(test)]
mod tests {
    use super::ContentId;

    #[test]
    fn content_ids_are_value_types() {
        assert_eq!(ContentId(7), ContentId(7));
        assert_ne!(ContentId(7), ContentId(8));
    }
}
