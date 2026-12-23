//! A network that delays messages, loses some, and can be cut.

use std::collections::BTreeSet;
use std::time::Duration;

use crate::node::NodeId;
use crate::rng::Rng;

/// How badly the network behaves.
#[derive(Debug, Clone)]
pub struct NetworkConfig {
    /// The shortest time a message can take.
    pub min_delay: Duration,
    /// The longest time a message can take.
    pub max_delay: Duration,
    /// How many messages in 100 are lost, on average.
    pub loss_percent: u64,
}

/// What becomes of a message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Delivery {
    /// It arrives after this long.
    After(Duration),
    /// It's lost by chance.
    Lost,
    /// It can't be sent, because the link is cut.
    Blocked,
}

/// Decides what happens to each message.
#[derive(Debug)]
pub struct Network {
    config: NetworkConfig,
    rng: Rng,
    cut_links: BTreeSet<(NodeId, NodeId)>,
}

impl Network {
    /// Creates a network with every link working.
    ///
    /// # Panics
    ///
    /// Panics if the shortest delay is longer than the longest, or the loss is more than 100 percent.
    pub fn new(config: NetworkConfig, rng: Rng) -> Self {
        assert!(
            config.min_delay <= config.max_delay,
            "min_delay must not be longer than max_delay"
        );
        assert!(
            config.loss_percent <= 100,
            "loss_percent must be 100 or less"
        );
        Self {
            config,
            rng,
            cut_links: BTreeSet::new(),
        }
    }

    /// Stops new messages between two nodes, in both directions.
    ///
    /// Messages already on their way still arrive.
    pub fn cut(&mut self, a: NodeId, b: NodeId) {
        self.cut_links.insert(link(a, b));
    }

    /// Lets messages through again after [`Network::cut`].
    pub fn restore(&mut self, a: NodeId, b: NodeId) {
        self.cut_links.remove(&link(a, b));
    }

    /// Decides what becomes of one message.
    pub fn send(&mut self, from: NodeId, to: NodeId) -> Delivery {
        // Both numbers are drawn even when the message is lost or the link is cut. Then changing the
        // loss or cutting a link doesn't change what happens to the messages around it.
        let lost = self.rng.chance(self.config.loss_percent);
        let delay = self.random_delay();

        if self.cut_links.contains(&link(from, to)) {
            Delivery::Blocked
        } else if lost {
            Delivery::Lost
        } else {
            Delivery::After(delay)
        }
    }

    fn random_delay(&mut self) -> Duration {
        let spread = self.config.max_delay - self.config.min_delay;
        let spread = u64::try_from(spread.as_nanos()).expect("delays must be under 500 years");
        self.config.min_delay + Duration::from_nanos(self.rng.below(spread + 1))
    }
}

/// Names a link the same way from either end.
fn link(a: NodeId, b: NodeId) -> (NodeId, NodeId) {
    (a.min(b), a.max(b))
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: NodeId = NodeId(0);
    const B: NodeId = NodeId(1);
    const C: NodeId = NodeId(2);
    const MIN: Duration = Duration::from_millis(10);
    const MAX: Duration = Duration::from_millis(20);

    fn network(loss_percent: u64) -> Network {
        let config = NetworkConfig {
            min_delay: MIN,
            max_delay: MAX,
            loss_percent,
        };
        Network::new(config, Rng::new(48213))
    }

    #[test]
    fn without_loss_every_message_arrives_within_the_delay_range() {
        let mut network = network(0);
        let delays: Vec<Duration> = (0..1_000)
            .map(|_| match network.send(A, B) {
                Delivery::After(delay) => delay,
                other => panic!("nothing should be lost, but got {other:?}"),
            })
            .collect();

        assert!(delays.iter().all(|delay| (MIN..=MAX).contains(delay)));

        // The whole range is used, not just part of it.
        let near = Duration::from_millis(1);
        assert!(delays.iter().any(|delay| *delay < MIN + near));
        assert!(delays.iter().any(|delay| *delay > MAX - near));
    }

    #[test]
    fn with_total_loss_nothing_arrives() {
        let mut network = network(100);

        assert!((0..1_000).all(|_| network.send(A, B) == Delivery::Lost));
    }

    #[test]
    fn the_loss_percentage_is_respected() {
        let mut network = network(30);
        let lost = (0..10_000)
            .filter(|_| network.send(A, B) == Delivery::Lost)
            .count();

        assert!((2_700..=3_300).contains(&lost), "lost {lost} of 10,000");
    }

    #[test]
    fn a_cut_blocks_both_directions_of_one_link_until_it_is_restored() {
        let mut network = network(0);

        network.cut(B, A);
        assert_eq!(network.send(A, B), Delivery::Blocked);
        assert_eq!(network.send(B, A), Delivery::Blocked);
        assert!(matches!(network.send(A, C), Delivery::After(_)));
        assert!(matches!(network.send(C, B), Delivery::After(_)));

        network.restore(A, B);
        assert!(matches!(network.send(A, B), Delivery::After(_)));
        assert!(matches!(network.send(B, A), Delivery::After(_)));
    }

    #[test]
    fn loss_and_cuts_do_not_change_the_delays_of_other_messages() {
        let mut healthy = network(0);
        let mut faulty = network(30);
        faulty.cut(A, C);

        for i in 0..1_000 {
            let to = if i % 3 == 0 { C } else { B };
            let expected = healthy.send(A, to);
            let actual = faulty.send(A, to);
            assert!(!matches!(actual, Delivery::After(_)) || actual == expected);
        }
    }

    #[test]
    #[should_panic(expected = "min_delay must not be longer than max_delay")]
    fn a_backwards_delay_range_is_refused() {
        let config = NetworkConfig {
            min_delay: MAX,
            max_delay: MIN,
            loss_percent: 0,
        };
        Network::new(config, Rng::new(1));
    }

    #[test]
    #[should_panic(expected = "loss_percent must be 100 or less")]
    fn more_than_total_loss_is_refused() {
        network(101);
    }
}
