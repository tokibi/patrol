//! The runtime implementation of `IdGenerator`. It returns a random UUID (v4).
//! The core does not use randomness directly (it does not enable `v4` of `uuid`), so the randomness lives here, in the shell.
use patrol_core::ids::IdGenerator;
use uuid::Uuid;

#[derive(Debug, Default)]
pub struct RandomIdGenerator;

impl IdGenerator for RandomIdGenerator {
    fn new_uuid(&mut self) -> Uuid {
        Uuid::new_v4()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_id_is_a_new_version_4_uuid() {
        let mut ids = RandomIdGenerator;
        let first = ids.new_uuid();
        let second = ids.new_uuid();

        assert_ne!(first, second);
        assert_eq!(first.get_version_num(), 4);
    }
}
