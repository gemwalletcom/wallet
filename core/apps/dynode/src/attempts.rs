use std::pin::Pin;
use std::time::Duration;

use futures::future::OptionFuture;
use futures::stream::{FuturesUnordered, StreamExt};
use tokio::time::{Sleep, sleep};

#[derive(Debug, PartialEq)]
pub(crate) enum Event<T> {
    Backup,
    Finished(T),
}

pub(crate) struct Attempts<F: Future> {
    running: FuturesUnordered<F>,
    backup: Option<Pin<Box<Sleep>>>,
}

impl<F: Future> Attempts<F> {
    pub(crate) fn new(first: F, backup: Option<Duration>) -> Self {
        Self {
            running: FuturesUnordered::from_iter([first]),
            backup: backup.map(|delay| Box::pin(sleep(delay))),
        }
    }

    pub(crate) fn push(&mut self, attempt: F) {
        self.running.push(attempt);
    }

    pub(crate) fn is_running(&self) -> bool {
        !self.running.is_empty()
    }

    pub(crate) async fn next(&mut self) -> Option<Event<F::Output>> {
        let event = tokio::select! {
            biased;
            output = self.running.next() => output.map(Event::Finished),
            Some(()) = OptionFuture::from(self.backup.as_mut()) => Some(Event::Backup),
        };
        self.backup = None;
        event
    }
}

#[cfg(test)]
mod tests {
    use futures::future::{BoxFuture, FutureExt};

    use super::*;

    fn answer(value: u8, delay: Duration) -> BoxFuture<'static, u8> {
        async move {
            sleep(delay).await;
            value
        }
        .boxed()
    }

    #[tokio::test(start_paused = true)]
    async fn test_backup_is_due_once_while_the_first_attempt_runs() {
        let mut attempts = Attempts::new(answer(1, Duration::from_secs(10)), Some(Duration::from_secs(1)));

        assert_eq!(attempts.next().await, Some(Event::Backup));
        attempts.push(answer(2, Duration::from_millis(100)));

        assert_eq!(attempts.next().await, Some(Event::Finished(2)));
        assert!(attempts.is_running());
        assert_eq!(attempts.next().await, Some(Event::Finished(1)));
        assert_eq!(attempts.next().await, None);
    }

    #[tokio::test(start_paused = true)]
    async fn test_no_backup_when_the_first_attempt_finishes_in_time() {
        let mut attempts = Attempts::new(answer(1, Duration::from_millis(100)), Some(Duration::from_secs(1)));

        assert_eq!(attempts.next().await, Some(Event::Finished(1)));
        attempts.push(answer(2, Duration::from_secs(5)));
        assert_eq!(attempts.next().await, Some(Event::Finished(2)));
    }

    #[tokio::test(start_paused = true)]
    async fn test_finished_attempt_wins_over_a_due_backup() {
        let mut attempts = Attempts::new(answer(1, Duration::from_secs(1)), Some(Duration::from_secs(1)));

        assert_eq!(attempts.next().await, Some(Event::Finished(1)));
    }

    #[tokio::test(start_paused = true)]
    async fn test_no_backup_without_a_delay() {
        let mut attempts = Attempts::new(answer(1, Duration::from_secs(10)), None);

        assert_eq!(attempts.next().await, Some(Event::Finished(1)));
        assert!(!attempts.is_running());
    }
}
