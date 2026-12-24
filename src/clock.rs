//! The clock and the timers that live streams run on: tokio's, and JavaScript's
//! where there is no tokio runtime and `std` has no clock.

#[cfg(not(all(target_family = "wasm", target_os = "unknown")))]
pub use tokio::time::{Instant, sleep_until};

#[cfg(all(target_family = "wasm", target_os = "unknown"))]
pub use javascript::{Instant, sleep_until};

#[cfg(all(target_family = "wasm", target_os = "unknown"))]
mod javascript {
    use std::future::Future;
    use std::pin::Pin;
    use std::task::{Context, Poll, ready};
    use std::time::Duration;

    use gloo_timers::future::TimeoutFuture;
    use send_wrapper::SendWrapper;
    pub use web_time::Instant;

    /// Each has a `setTimeout` of its own. On Cloudflare Workers one belongs to
    /// the request that set it, so a timer that several streams shared would
    /// stop with whichever of them set it.
    pub struct Sleep {
        until: Instant,
        timer: Option<SendWrapper<TimeoutFuture>>,
    }

    pub const fn sleep_until(until: Instant) -> Sleep {
        Sleep { until, timer: None }
    }

    impl Sleep {
        pub fn reset(mut self: Pin<&mut Self>, until: Instant) {
            *self = sleep_until(until);
        }
    }

    impl Future for Sleep {
        type Output = ();

        fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
            // A timer may go off a little early, and none can be set for more
            // than 24 days, so the clock has the last word.
            loop {
                let left = self.until.saturating_duration_since(Instant::now());
                if left.is_zero() {
                    return Poll::Ready(());
                }
                let timer = self.timer.get_or_insert_with(|| {
                    SendWrapper::new(TimeoutFuture::new(milliseconds(left)))
                });
                ready!(Pin::new(&mut **timer).poll(cx));
                self.timer = None;
            }
        }
    }

    /// `left`, rounded up, or the most that `setTimeout` takes.
    fn milliseconds(left: Duration) -> u32 {
        let most = i32::MAX.unsigned_abs();
        u32::try_from(left.as_nanos().div_ceil(1_000_000)).map_or(most, |left| left.min(most))
    }
}
