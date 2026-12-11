use std::collections::HashSet;

use proptest::prelude::*;

use super::*;
use crate::test_support as td;

fn ch(n: u128) -> ChannelConfig {
    td::channel(n, &format!("c{n}"))
}

fn q(id: u128, channel: &ChannelConfig) -> QueryConfig {
    td::query_with(id, &format!("q{id}"), channel.id)
}

fn ids(queries: &[QueryConfig]) -> Vec<u128> {
    queries
        .iter()
        .map(|query| query.id.as_uuid().as_u128())
        .collect()
}

fn channel_of(queries: &[QueryConfig], id: u128) -> ChannelId {
    queries
        .iter()
        .find(|query| query.id == QueryId::from_u128(id))
        .unwrap()
        .channel_id
}

fn group(channel: &ChannelConfig) -> SidebarGroup {
    SidebarGroup::Channel {
        channel_id: channel.id,
    }
}

fn row(id: u128, after: bool) -> QueryDropTarget {
    QueryDropTarget::Query {
        query_id: QueryId::from_u128(id),
        after,
    }
}

#[test]
fn groups_follow_the_channel_order_and_keep_the_saved_order_of_queries() {
    let (a, b) = (ch(1), ch(2));
    let queries = [q(1, &b), q(2, &a), q(3, &b), q(4, &a)];

    let channels = [a.clone(), b.clone()];
    let groups = channel_groups(&channels, &queries);

    assert_eq!(groups.len(), 2);
    assert_eq!(ids(&groups[0].configs), [2, 4]);
    assert_eq!(ids(&groups[1].configs), [1, 3]);
    assert_eq!(groups[0].group(), group(&a));
}

#[test]
fn empty_channels_are_listed_and_dangling_queries_form_a_last_group() {
    let (a, b) = (ch(1), ch(2));
    let gone = ch(9);
    let queries = [q(1, &a), q(2, &gone)];

    let channels = [a, b];
    let groups = channel_groups(&channels, &queries);

    assert_eq!(groups.len(), 3);
    assert!(groups[1].configs.is_empty());
    assert_eq!(groups[2].channel, None);
    assert_eq!(ids(&groups[2].configs), [2]);
    assert_eq!(groups[2].group(), SidebarGroup::Unaffiliated);
}

#[test]
fn no_unaffiliated_group_without_dangling_queries() {
    let a = ch(1);
    let channels = [a.clone()];
    assert_eq!(channel_groups(&channels, &[q(1, &a)]).len(), 1);
    assert!(channel_groups(&channels, &[])
        .iter()
        .all(|g| g.channel.is_some()));
}

#[test]
fn group_keys_are_the_channel_id_or_unaffiliated() {
    let a = ch(1);
    assert_eq!(group(&a).key(), a.id.to_string());
    assert_eq!(SidebarGroup::Unaffiliated.key(), "unaffiliated");
}

#[test]
fn dropping_on_the_upper_half_of_a_row_inserts_before_it() {
    let a = ch(1);
    let queries = [q(1, &a), q(2, &a), q(3, &a)];

    let moved = moved_queries(&[a], &queries, QueryId::from_u128(3), row(1, false)).unwrap();

    assert_eq!(ids(&moved), [3, 1, 2]);
}

#[test]
fn dropping_on_the_lower_half_of_a_row_inserts_after_it() {
    let a = ch(1);
    let queries = [q(1, &a), q(2, &a), q(3, &a)];

    let moved = moved_queries(&[a], &queries, QueryId::from_u128(1), row(2, true)).unwrap();

    assert_eq!(ids(&moved), [2, 1, 3]);
}

#[test]
fn dropping_on_a_row_of_another_channel_reassigns_the_channel() {
    let (a, b) = (ch(1), ch(2));
    let queries = [q(1, &a), q(2, &b)];

    let moved = moved_queries(
        &[a.clone(), b.clone()],
        &queries,
        QueryId::from_u128(1),
        row(2, true),
    )
    .unwrap();

    assert_eq!(ids(&moved), [2, 1]);
    assert_eq!(channel_of(&moved, 1), b.id);
}

#[test]
fn dropping_on_a_header_inserts_at_the_start_of_that_group() {
    let (a, b) = (ch(1), ch(2));
    let queries = [q(1, &a), q(2, &b), q(3, &b)];

    let moved = moved_queries(
        &[a.clone(), b.clone()],
        &queries,
        QueryId::from_u128(1),
        QueryDropTarget::GroupHeader { group: group(&b) },
    )
    .unwrap();

    // Group a becomes empty, and the query goes to the start of group b
    assert_eq!(ids(&moved), [1, 2, 3]);
    assert_eq!(channel_of(&moved, 1), b.id);
}

#[test]
fn dropping_on_the_header_of_a_later_empty_channel_goes_after_earlier_groups() {
    let (a, b) = (ch(1), ch(2));
    let queries = [q(1, &a), q(2, &a)];

    let moved = moved_queries(
        &[a, b.clone()],
        &queries,
        QueryId::from_u128(1),
        QueryDropTarget::GroupHeader { group: group(&b) },
    )
    .unwrap();

    assert_eq!(ids(&moved), [2, 1]);
    assert_eq!(channel_of(&moved, 1), b.id);
}

#[test]
fn dropping_on_the_header_of_the_own_group_moves_to_the_front() {
    let a = ch(1);
    let queries = [q(1, &a), q(2, &a), q(3, &a)];

    let moved = moved_queries(
        std::slice::from_ref(&a),
        &queries,
        QueryId::from_u128(3),
        QueryDropTarget::GroupHeader { group: group(&a) },
    )
    .unwrap();

    assert_eq!(ids(&moved), [3, 1, 2]);
}

#[test]
fn dropping_on_the_header_of_a_deleted_channel_keeps_the_channel_and_goes_last() {
    let (a, gone) = (ch(1), ch(9));
    let queries = [q(1, &a), q(2, &a)];

    let moved = moved_queries(
        std::slice::from_ref(&a),
        &queries,
        QueryId::from_u128(1),
        QueryDropTarget::GroupHeader {
            group: group(&gone),
        },
    )
    .unwrap();

    assert_eq!(ids(&moved), [2, 1]);
    assert_eq!(channel_of(&moved, 1), a.id);
}

#[test]
fn dropping_on_the_unaffiliated_header_inserts_before_the_dangling_queries() {
    let (a, gone) = (ch(1), ch(9));
    let queries = [q(1, &a), q(2, &gone), q(3, &gone)];

    let moved = moved_queries(
        std::slice::from_ref(&a),
        &queries,
        QueryId::from_u128(1),
        QueryDropTarget::GroupHeader {
            group: SidebarGroup::Unaffiliated,
        },
    )
    .unwrap();

    // It goes to the start of the unaffiliated group, but its channel does not change
    assert_eq!(ids(&moved), [1, 2, 3]);
    assert_eq!(channel_of(&moved, 1), a.id);
}

#[test]
fn a_dangling_query_can_be_adopted_by_dropping_it_on_a_channel_row() {
    let (a, gone) = (ch(1), ch(9));
    let queries = [q(1, &a), q(2, &gone)];

    let moved = moved_queries(
        std::slice::from_ref(&a),
        &queries,
        QueryId::from_u128(2),
        row(1, true),
    )
    .unwrap();

    assert_eq!(ids(&moved), [1, 2]);
    assert_eq!(channel_of(&moved, 2), a.id);
}

#[test]
fn dropping_on_a_row_of_a_dangling_query_keeps_the_channel() {
    let (a, gone) = (ch(1), ch(9));
    let queries = [q(1, &a), q(2, &gone)];

    let moved = moved_queries(
        std::slice::from_ref(&a),
        &queries,
        QueryId::from_u128(1),
        row(2, false),
    )
    .unwrap();

    assert_eq!(ids(&moved), [1, 2]);
    assert_eq!(channel_of(&moved, 1), a.id);
}

#[test]
fn the_saved_order_is_normalized_to_the_display_order() {
    let (a, b) = (ch(1), ch(2));
    // The stored order disagrees with the group order
    let queries = [q(1, &b), q(2, &a), q(3, &b), q(4, &a)];

    let moved = moved_queries(
        &[a.clone(), b.clone()],
        &queries,
        QueryId::from_u128(4),
        row(2, true),
    )
    .unwrap();

    assert_eq!(ids(&moved), [2, 4, 1, 3]);
}

#[test]
fn moving_nothing_returns_none() {
    let a = ch(1);
    let queries = [q(1, &a), q(2, &a)];
    let channels = [a];

    // A drop on itself
    assert_eq!(
        moved_queries(&channels, &queries, QueryId::from_u128(1), row(1, true)),
        None
    );
    // A query that does not exist, and a drop target row that does not exist
    assert_eq!(
        moved_queries(&channels, &queries, QueryId::from_u128(9), row(1, true)),
        None
    );
    assert_eq!(
        moved_queries(&channels, &queries, QueryId::from_u128(1), row(9, true)),
        None
    );
}

#[test]
fn channels_move_before_or_after_the_target() {
    let (a, b, c) = (ch(1), ch(2), ch(3));
    let channels = [a.clone(), b.clone(), c.clone()];

    let before = moved_channels(&channels, c.id, group(&a), false).unwrap();
    let after = moved_channels(&channels, a.id, group(&b), true).unwrap();

    assert_eq!(
        before.iter().map(|x| x.id).collect::<Vec<_>>(),
        [c.id, a.id, b.id]
    );
    assert_eq!(
        after.iter().map(|x| x.id).collect::<Vec<_>>(),
        [b.id, a.id, c.id]
    );
}

#[test]
fn dropping_a_channel_on_the_unaffiliated_group_or_a_deleted_one_moves_it_last() {
    let (a, b, c) = (ch(1), ch(2), ch(3));
    let channels = [a.clone(), b.clone(), c.clone()];

    let to_unaffiliated =
        moved_channels(&channels, a.id, SidebarGroup::Unaffiliated, false).unwrap();
    let to_deleted = moved_channels(&channels, a.id, group(&ch(9)), false).unwrap();

    assert_eq!(
        to_unaffiliated.iter().map(|x| x.id).collect::<Vec<_>>(),
        [b.id, c.id, a.id]
    );
    assert_eq!(to_deleted, to_unaffiliated);
}

#[test]
fn moving_a_channel_onto_itself_or_a_missing_one_returns_none() {
    let (a, b) = (ch(1), ch(2));
    let channels = [a.clone(), b.clone()];

    assert_eq!(moved_channels(&channels, a.id, group(&a), true), None);
    assert_eq!(moved_channels(&channels, ch(9).id, group(&a), true), None);
}

proptest! {
    #[test]
    fn reordering_queries_keeps_the_set_and_the_count(
        channel_of_query in proptest::collection::vec(0usize..4, 1..8),
        dragged in 0usize..8,
        target_kind in 0u8..3,
        target in 0usize..8,
        after in any::<bool>(),
    ) {
        // Channels 0 to 2 exist, and 3 is deleted
        let channels: Vec<ChannelConfig> = (0..3).map(|n| ch(n + 1)).collect();
        let queries: Vec<QueryConfig> = channel_of_query
            .iter()
            .enumerate()
            .map(|(index, c)| td::query_with(index as u128 + 1, "q", ch(*c as u128 + 1).id))
            .collect();
        let dragged = QueryId::from_u128((dragged % queries.len()) as u128 + 1);
        let target = match target_kind {
            0 => QueryDropTarget::Query {
                query_id: QueryId::from_u128((target % queries.len()) as u128 + 1),
                after,
            },
            1 => QueryDropTarget::GroupHeader { group: group(&ch((target % 4) as u128 + 1)) },
            _ => QueryDropTarget::GroupHeader { group: SidebarGroup::Unaffiliated },
        };

        if let Some(moved) = moved_queries(&channels, &queries, dragged, target) {
            prop_assert_eq!(moved.len(), queries.len());
            let before: HashSet<_> = queries.iter().map(|x| x.id).collect();
            let after: HashSet<_> = moved.iter().map(|x| x.id).collect();
            prop_assert_eq!(before, after);
            // The assignment of queries other than the moved one does not change
            for query in &moved {
                if query.id != dragged {
                    let original = queries.iter().find(|x| x.id == query.id).unwrap();
                    prop_assert_eq!(query.channel_id, original.channel_id);
                }
            }
        }
    }

    #[test]
    fn reordering_channels_keeps_the_set(
        count in 1usize..6, dragged in 0usize..6, target in 0usize..7, after in any::<bool>(),
    ) {
        let channels: Vec<ChannelConfig> = (0..count).map(|n| ch(n as u128 + 1)).collect();
        let dragged = channels[dragged % count].id;
        let target = if target % 7 == 6 {
            SidebarGroup::Unaffiliated
        } else {
            SidebarGroup::Channel { channel_id: ch((target % 7) as u128 + 1).id }
        };

        if let Some(moved) = moved_channels(&channels, dragged, target, after) {
            let before: HashSet<_> = channels.iter().map(|x| x.id).collect();
            let after: HashSet<_> = moved.iter().map(|x| x.id).collect();
            prop_assert_eq!(moved.len(), channels.len());
            prop_assert_eq!(before, after);
        }
    }

    #[test]
    fn moving_a_query_twice_to_the_same_place_changes_nothing_more(
        channel_of_query in proptest::collection::vec(0usize..3, 2..7),
        dragged in 0usize..7, target in 0usize..7, after in any::<bool>(),
    ) {
        let channels: Vec<ChannelConfig> = (0..3).map(|n| ch(n + 1)).collect();
        let queries: Vec<QueryConfig> = channel_of_query
            .iter()
            .enumerate()
            .map(|(index, c)| td::query_with(index as u128 + 1, "q", ch(*c as u128 + 1).id))
            .collect();
        let dragged = QueryId::from_u128((dragged % queries.len()) as u128 + 1);
        let target = QueryDropTarget::Query {
            query_id: QueryId::from_u128((target % queries.len()) as u128 + 1),
            after,
        };

        if let Some(once) = moved_queries(&channels, &queries, dragged, target) {
            // Repeating the same instruction gives the same result from the second time on (the stored order is already normalized to the display order)
            if let Some(twice) = moved_queries(&channels, &once, dragged, target) {
                let thrice = moved_queries(&channels, &twice, dragged, target);
                prop_assert_eq!(thrice.unwrap_or_else(|| twice.clone()), twice);
            }
        }
    }
}
