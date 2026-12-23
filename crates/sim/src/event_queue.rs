//! Simulated time, and the events waiting to happen in it.

use std::collections::BTreeMap;
use std::time::Duration;

/// Hands out events in time order, and moves the simulated clock as it does.
///
/// Time never passes by itself. It jumps from one event to the next, so an hour in which nothing
/// happens costs nothing to simulate.
///
/// Events due at the same moment come out in the order they were scheduled.
#[derive(Debug)]
pub struct EventQueue<E> {
    now: Duration,
    next_id: u64,
    // Sorted by time, then by id. The id counts up, so it settles ties the same way in every run.
    waiting: BTreeMap<(Duration, u64), E>,
}

impl<E> EventQueue<E> {
    /// Creates an empty queue with its clock at zero.
    pub fn new() -> Self {
        Self {
            now: Duration::ZERO,
            next_id: 0,
            waiting: BTreeMap::new(),
        }
    }

    /// Returns the simulated time since the start of the run.
    pub fn now(&self) -> Duration {
        self.now
    }

    /// Returns when the next event is due, or `None` if nothing is waiting.
    pub fn next_time(&self) -> Option<Duration> {
        let ((time, _), _) = self.waiting.first_key_value()?;
        Some(*time)
    }

    /// Moves the clock forward to `time`, or leaves it alone if it's already later.
    ///
    /// # Panics
    ///
    /// Panics if this would skip a waiting event.
    pub fn advance_to(&mut self, time: Duration) {
        assert!(
            self.next_time().is_none_or(|next| next >= time),
            "advancing the clock would skip an event"
        );
        self.now = self.now.max(time);
    }

    /// Schedules `event` to happen `delay` from now.
    ///
    /// A delay can't be negative, so nothing can be scheduled in the past.
    pub fn schedule(&mut self, delay: Duration, event: E) {
        self.waiting.insert((self.now + delay, self.next_id), event);
        self.next_id += 1;
    }

    /// Moves the clock to the next event and returns it, or returns `None` if nothing is waiting.
    pub fn pop(&mut self) -> Option<E> {
        let ((time, _), event) = self.waiting.pop_first()?;
        self.now = time;
        Some(event)
    }
}

impl<E> Default for EventQueue<E> {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn ms(millis: u64) -> Duration {
        Duration::from_millis(millis)
    }

    #[test]
    fn an_empty_queue_gives_nothing_and_time_stands_still() {
        let mut queue = EventQueue::<&str>::new();

        assert_eq!(queue.pop(), None);
        assert_eq!(queue.now(), Duration::ZERO);
    }

    #[test]
    fn the_earliest_event_comes_out_first() {
        let mut queue = EventQueue::new();
        queue.schedule(ms(30), "third");
        queue.schedule(ms(10), "first");
        queue.schedule(ms(20), "second");

        assert_eq!(queue.pop(), Some("first"));
        assert_eq!(queue.pop(), Some("second"));
        assert_eq!(queue.pop(), Some("third"));
        assert_eq!(queue.pop(), None);
    }

    #[test]
    fn events_at_the_same_time_keep_the_order_they_were_scheduled_in() {
        let mut queue = EventQueue::new();
        for event in 0..100 {
            queue.schedule(ms(5), event);
        }

        let order: Vec<i32> = std::iter::from_fn(|| queue.pop()).collect();

        assert_eq!(order, (0..100).collect::<Vec<_>>());
    }

    #[test]
    fn time_moves_only_when_an_event_is_taken() {
        let mut queue = EventQueue::new();
        queue.schedule(ms(3_600_000), "an hour later");
        assert_eq!(queue.now(), Duration::ZERO);

        queue.pop();
        assert_eq!(queue.now(), ms(3_600_000));
    }

    #[test]
    fn looking_at_the_next_time_changes_nothing() {
        let mut queue = EventQueue::new();
        assert_eq!(queue.next_time(), None);

        queue.schedule(ms(20), "later");
        queue.schedule(ms(10), "sooner");

        assert_eq!(queue.next_time(), Some(ms(10)));
        assert_eq!(queue.now(), Duration::ZERO);
        assert_eq!(queue.pop(), Some("sooner"));
    }

    #[test]
    fn the_clock_can_be_moved_forward_but_never_back() {
        let mut queue = EventQueue::<&str>::new();

        queue.advance_to(ms(10));
        assert_eq!(queue.now(), ms(10));

        queue.advance_to(ms(5));
        assert_eq!(queue.now(), ms(10));
    }

    #[test]
    #[should_panic(expected = "would skip an event")]
    fn the_clock_cannot_be_moved_past_a_waiting_event() {
        let mut queue = EventQueue::new();
        queue.schedule(ms(10), "waiting");
        queue.advance_to(ms(11));
    }

    #[test]
    fn delays_count_from_the_current_time() {
        let mut queue = EventQueue::new();
        queue.schedule(ms(10), "ping");
        queue.pop();
        queue.schedule(ms(10), "pong");
        queue.pop();

        assert_eq!(queue.now(), ms(20));
    }
}
