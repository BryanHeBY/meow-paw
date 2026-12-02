use super::{connection_transport, destination_label, page_search::Pattern};
use meow_paw::{
    engine::controller::Connection,
    i18n::{Locale, Message},
};
use std::cmp::Reverse;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum ConnectionProtocol {
    #[default]
    All,
    Tcp,
    Udp,
}

impl ConnectionProtocol {
    pub(super) fn next(self) -> Self {
        match self {
            Self::All => Self::Tcp,
            Self::Tcp => Self::Udp,
            Self::Udp => Self::All,
        }
    }

    pub(super) fn label(self, locale: Locale) -> &'static str {
        match (self, locale) {
            (Self::All, Locale::En) => "Protocol: All",
            (Self::All, Locale::ZhCn) => "协议：全部",
            (Self::Tcp, Locale::En) => "Protocol: TCP",
            (Self::Tcp, Locale::ZhCn) => "协议：TCP",
            (Self::Udp, Locale::En) => "Protocol: UDP",
            (Self::Udp, Locale::ZhCn) => "协议：UDP",
        }
    }

    pub(super) fn matches(self, c: &Connection) -> bool {
        match self {
            Self::All => true,
            Self::Tcp => c
                .metadata
                .network
                .as_deref()
                .is_some_and(|n| n.eq_ignore_ascii_case("tcp")),
            Self::Udp => c
                .metadata
                .network
                .as_deref()
                .is_some_and(|n| n.eq_ignore_ascii_case("udp")),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum ConnectionOrder {
    #[default]
    Original,
    Destination,
    TotalData,
    LiveRate,
}

impl ConnectionOrder {
    pub(super) fn next(self, history: bool) -> Self {
        match self {
            Self::Original => Self::Destination,
            Self::Destination => Self::TotalData,
            Self::TotalData if !history => Self::LiveRate,
            Self::TotalData | Self::LiveRate => Self::Original,
        }
    }

    pub(super) fn message(self) -> Message {
        match self {
            Self::Original => Message::ConnectionSortOriginal,
            Self::Destination => Message::ConnectionSortDestination,
            Self::TotalData => Message::ConnectionSortTotalData,
            Self::LiveRate => Message::ConnectionSortLiveRate,
        }
    }
}

pub(super) struct ConnectionListRow<'a> {
    pub(super) index: usize,
    pub(super) connection: &'a Connection,
    pub(super) destination: String,
    pub(super) route: String,
}

fn labels(c: &Connection) -> (String, String) {
    let target = if c.metadata.host.is_empty() {
        &c.metadata.destination_ip
    } else {
        &c.metadata.host
    };
    (
        destination_label(target, &c.metadata.destination_port),
        c.chains
            .iter()
            .rev()
            .map(String::as_str)
            .collect::<Vec<_>>()
            .join(" / "),
    )
}

fn matches_labels(c: &Connection, destination: &str, route: &str, pattern: &Pattern) -> bool {
    [
        destination,
        route,
        &c.rule,
        &c.rule_payload,
        &c.metadata.process,
        &c.metadata.process_path,
        &c.metadata.source_ip,
        &c.metadata.sniff_host,
        &c.metadata.conn_type,
        connection_transport(c.metadata.network.as_deref(), ""),
    ]
    .into_iter()
    .any(|label| !label.is_empty() && pattern.matches(label))
}

pub(super) fn matches_connection(c: &Connection, pattern: &Pattern) -> bool {
    let (destination, route) = labels(c);
    matches_labels(c, &destination, &route, pattern)
}

pub(super) fn matching_connections<'a>(
    connections: impl Iterator<Item = &'a Connection>,
    pattern: &Pattern,
    order: ConnectionOrder,
    protocol: ConnectionProtocol,
) -> Vec<ConnectionListRow<'a>> {
    let mut rows: Vec<_> = connections
        .enumerate()
        .filter_map(|(index, connection)| {
            let (destination, route) = labels(connection);
            (protocol.matches(connection)
                && matches_labels(connection, &destination, &route, pattern))
            .then_some(ConnectionListRow {
                index,
                connection,
                destination,
                route,
            })
        })
        .collect();
    match order {
        ConnectionOrder::Original | ConnectionOrder::LiveRate => {}
        ConnectionOrder::Destination => rows.sort_by_cached_key(|row| {
            let has_destination = !row.connection.metadata.host.is_empty()
                || !row.connection.metadata.destination_ip.is_empty();
            (!has_destination, row.destination.to_lowercase(), row.index)
        }),
        ConnectionOrder::TotalData => rows.sort_unstable_by_key(|row| {
            let total = total_bytes(row.connection);
            (total.is_none(), Reverse(total), row.index)
        }),
    }
    rows
}

pub(super) fn sort_live_rates(rows: &mut [ConnectionListRow<'_>], rates: &[Option<u64>]) {
    rows.sort_unstable_by_key(|row| {
        let rate = rates.get(row.index).copied().flatten();
        (rate.is_none(), Reverse(rate), row.index)
    });
}

fn total_bytes(c: &Connection) -> Option<u128> {
    // An unreported direction cannot be treated as zero. Widen before adding.
    Some(u128::from(c.upload?) + u128::from(c.download?))
}

#[cfg(test)]
mod tests {
    use super::*;
    use meow_paw::engine::controller::Metadata;

    fn row(id: &str, host: &str, upload: Option<u64>, download: Option<u64>) -> Connection {
        Connection {
            id: id.into(),
            metadata: Metadata {
                host: host.into(),
                ..Default::default()
            },
            upload,
            download,
            ..Default::default()
        }
    }

    #[test]
    fn connection_order_preserves_indices_with_duplicate_ids_and_case_folded_ties() {
        let sample = [
            row("duplicate", "Zulu", Some(1), Some(2)),
            row("middle", "Alpha", Some(2), Some(1)),
            row("duplicate", "ALPHA", Some(1), Some(2)),
            row("unspecified", "", None, None),
        ];
        let indices = |order| {
            matching_connections(
                sample.iter(),
                &Pattern::plain(""),
                order,
                ConnectionProtocol::All,
            )
            .into_iter()
            .map(|row| row.index)
            .collect::<Vec<_>>()
        };
        assert_eq!(indices(ConnectionOrder::Original), [0, 1, 2, 3]);
        assert_eq!(indices(ConnectionOrder::Destination), [1, 2, 0, 3]);
        assert_eq!(indices(ConnectionOrder::TotalData), [0, 1, 2, 3]);

        let filtered = matching_connections(
            sample.iter(),
            &Pattern::plain("alpha"),
            ConnectionOrder::Destination,
            ConnectionProtocol::All,
        );
        assert_eq!(
            filtered.iter().map(|row| row.index).collect::<Vec<_>>(),
            [1, 2]
        );
        assert!(std::ptr::eq(filtered[1].connection, &sample[2]));
        assert_eq!(filtered[1].connection.id, "duplicate");
        assert_eq!(filtered[1].destination, "ALPHA");
    }

    #[test]
    fn live_rate_sort_keeps_unknown_last_and_uses_original_row_index_after_filtering() {
        let sample = [
            row("1", "match", Some(5), Some(5)),
            row("2", "excluded", Some(5), Some(5)),
            row("3", "match", Some(5), Some(5)),
            row("4", "match", Some(5), Some(5)),
        ];
        let mut rows = matching_connections(
            sample.iter(),
            &Pattern::plain("match"),
            ConnectionOrder::LiveRate,
            ConnectionProtocol::All,
        );
        sort_live_rates(&mut rows, &[Some(0), Some(100), None, Some(5)]);
        assert_eq!(
            rows.iter().map(|row| row.index).collect::<Vec<_>>(),
            [3, 0, 2]
        );
        assert_eq!(
            ConnectionOrder::TotalData.next(false),
            ConnectionOrder::LiveRate
        );
        assert_eq!(
            ConnectionOrder::TotalData.next(true),
            ConnectionOrder::Original
        );
    }

    #[test]
    fn connection_search_uses_reported_process_attribution() {
        let attributed: Connection = serde_json::from_str(
            r#"{"id":"process","metadata":{"process":"MediaPlayer","processPath":"/Applications/Player.app"}}"#,
        )
        .unwrap();
        let not_attributed: Connection = serde_json::from_str(
            r#"{"id":"unknown","metadata":{"process":null,"processPath":null}}"#,
        )
        .unwrap();
        assert!(matches_connection(
            &attributed,
            &Pattern::plain("mediaplayer")
        ));
        assert!(matches_connection(
            &attributed,
            &Pattern::plain("player.app")
        ));
        assert!(!matches_connection(
            &not_attributed,
            &Pattern::plain("player")
        ));
    }

    #[test]
    fn protocol_and_text_compose_with_stable_order_for_either_list() {
        let mut sample = [
            row("tcp-z", "match-z", Some(1), Some(1)),
            row("udp", "match-a", Some(5), Some(5)),
            row("tcp-a", "match-a", Some(5), Some(5)),
            row("missing", "match-b", None, None),
            row("unknown", "match-c", None, None),
            row("other", "other", Some(0), Some(0)),
        ];
        for (row, network) in sample.iter_mut().zip([
            Some("TcP"),
            Some("uDp"),
            Some("TCP"),
            None,
            Some("quic"),
            Some("tcp"),
        ]) {
            row.metadata.network = network.map(str::to_owned);
        }
        {
            let rows = &sample[..];
            let indices = |query, protocol, order| {
                matching_connections(rows.iter(), &Pattern::plain(query), order, protocol)
                    .iter()
                    .map(|row| row.index)
                    .collect::<Vec<_>>()
            };
            assert_eq!(
                indices("", ConnectionProtocol::All, ConnectionOrder::Original),
                [0, 1, 2, 3, 4, 5]
            );
            assert_eq!(
                indices(
                    "match",
                    ConnectionProtocol::Tcp,
                    ConnectionOrder::Destination
                ),
                [2, 0]
            );
            assert_eq!(
                indices("match", ConnectionProtocol::Udp, ConnectionOrder::Original),
                [1]
            );
            assert_eq!(
                indices("", ConnectionProtocol::Tcp, ConnectionOrder::TotalData),
                [2, 0, 5]
            );
            assert_eq!(
                indices("match", ConnectionProtocol::All, ConnectionOrder::Original),
                [0, 1, 2, 3, 4]
            );
        }
        assert_eq!(ConnectionProtocol::All.label(Locale::En), "Protocol: All");
        assert_eq!(ConnectionProtocol::All.label(Locale::ZhCn), "协议：全部");
    }

    #[test]
    fn connection_total_order_widens_numbers_and_puts_unknown_after_real_zero() {
        let sample = [
            row("partial", "a", Some(u64::MAX), None),
            row("overflow", "b", Some(u64::MAX), Some(u64::MAX)),
            row("zero", "c", Some(0), Some(0)),
            row("missing", "d", None, None),
            row("max", "e", Some(u64::MAX), Some(0)),
            row("above-max", "f", Some(1), Some(u64::MAX)),
            row("second-zero", "g", Some(0), Some(0)),
        ];
        let ordered = matching_connections(
            sample.iter(),
            &Pattern::plain(""),
            ConnectionOrder::TotalData,
            ConnectionProtocol::All,
        );
        assert_eq!(
            ordered.into_iter().map(|row| row.index).collect::<Vec<_>>(),
            [1, 5, 4, 2, 6, 0, 3],
        );
        assert_eq!(total_bytes(&sample[1]), Some(u128::from(u64::MAX) * 2));
        assert_eq!(total_bytes(&sample[2]), Some(0));
        assert_eq!(total_bytes(&sample[0]), None);
    }
}
