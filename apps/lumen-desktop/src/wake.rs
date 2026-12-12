//! One pending wake per desktop regardless of PTY count or output volume.
//! Bytes remain in the existing bounded channels. Notify retains its permit
//! even if a shell writes before Iced starts polling this subscription.
use super::Message;
use iced::{
    futures::{stream, Stream},
    Subscription,
};
use std::{
    hash::{Hash, Hasher},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
};
use tokio::sync::Notify;

#[derive(Default)]
struct Inner {
    signal: Notify,
    queued: AtomicBool,
}

#[derive(Clone, Default)]
pub(super) struct Wake(Arc<Inner>);

impl Hash for Wake {
    fn hash<H: Hasher>(&self, state: &mut H) {
        Arc::as_ptr(&self.0).hash(state);
    }
}

impl Wake {
    pub(super) fn callback(&self) -> Arc<dyn Fn() + Send + Sync> {
        let wake = self.clone();
        Arc::new(move || wake.notify())
    }
    pub(super) fn notify(&self) {
        if !self.0.queued.swap(true, Ordering::AcqRel) {
            self.0.signal.notify_one();
        }
    }
    pub(super) fn acknowledge(&self) {
        // Clear BEFORE draining. A writer racing the last try_recv will
        // either be seen by this drain or leave a new notification.
        self.0.queued.swap(false, Ordering::AcqRel);
    }
    pub(super) fn subscription(&self) -> Subscription<Message> {
        Subscription::run_with(self.clone(), Self::stream)
    }
    fn stream(wake: &Wake) -> impl Stream<Item = Message> + use<> {
        stream::unfold(wake.clone(), |wake| async move {
            wake.0.signal.notified().await;
            Some((Message::Tick, wake))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use iced::futures::{FutureExt, StreamExt};

    #[test]
    fn startup_and_bursts_coalesce_until_the_next_drain() {
        let wake = Wake::default();
        let send = wake.callback();
        send();
        let mut events = Box::pin(Wake::stream(&wake));
        assert!(matches!(
            events.next().now_or_never(),
            Some(Some(Message::Tick))
        ));
        for _ in 0..1000 {
            send();
        }
        assert!(events.next().now_or_never().is_none());
        wake.acknowledge();
        send();
        assert!(matches!(
            events.next().now_or_never(),
            Some(Some(Message::Tick))
        ));
    }
}
