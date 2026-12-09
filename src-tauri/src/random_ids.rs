//! `IdGenerator` の実行時の実装。乱数のUUID(v4)を返す。
//! コアは乱数を直接使わない(`uuid` の `v4` を有効にしていない)ため、乱数はここ(シェル)で持つ。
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
