/// Anything with a stable string identity and a creation timestamp (Unix ms).
pub trait Entity {
    fn id(&self) -> &str;
    fn created_at(&self) -> i64;
}

pub fn find_by_id<'a, E: Entity>(items: &'a [E], id: &str) -> Option<&'a E> {
    items.iter().find(|item| item.id() == id)
}

pub fn find_by_id_mut<'a, E: Entity>(items: &'a mut [E], id: &str) -> Option<&'a mut E> {
    items.iter_mut().find(|item| item.id() == id)
}

/// Removes the entity with `id`; returns it if it existed.
pub fn remove_by_id<E: Entity>(items: &mut Vec<E>, id: &str) -> Option<E> {
    let index = items.iter().position(|item| item.id() == id)?;
    Some(items.remove(index))
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Item(&'static str);

    impl Entity for Item {
        fn id(&self) -> &str {
            self.0
        }
        fn created_at(&self) -> i64 {
            0
        }
    }

    #[test]
    fn lookup_and_remove() {
        let mut items = vec![Item("a"), Item("b")];
        assert!(find_by_id(&items, "b").is_some());
        assert!(find_by_id(&items, "c").is_none());
        assert!(find_by_id_mut(&mut items, "a").is_some());
        assert_eq!(remove_by_id(&mut items, "a").map(|item| item.0), Some("a"));
        assert_eq!(items.len(), 1);
        assert!(remove_by_id(&mut items, "a").is_none());
    }
}
