//! Retry và circuit breaker. Giải thích từng dòng ở lessons/17-resilience, đây là bản tổng quát
//! hơn: dùng được với mọi kiểu lỗi.

use std::{
    sync::{Mutex, PoisonError},
    time::Duration,
};

use tokio::time::{Instant, sleep};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CallError<E> {
    /// Cầu dao đang ngắt, chưa hề gọi
    CircuitOpen,
    Failed(E),
}

pub struct Retry {
    pub max_attempts: u32,
    pub base: Duration,
    pub cap: Duration,
}

impl Retry {
    fn delay(&self, attempt: u32) -> Duration {
        let max = self.cap.min(self.base * 2u32.saturating_pow(attempt));
        max.mul_f64(fastrand::f64())
    }

    /// Chỉ dùng cho thao tác idempotent!
    pub async fn run<T, E, F>(
        &self,
        is_transient: impl Fn(&E) -> bool,
        mut op: impl FnMut() -> F,
    ) -> Result<T, CallError<E>>
    where
        F: Future<Output = Result<T, CallError<E>>>,
    {
        let mut attempt = 0;
        loop {
            match op().await {
                Err(CallError::Failed(e))
                    if is_transient(&e) && attempt + 1 < self.max_attempts =>
                {
                    sleep(self.delay(attempt)).await;
                    attempt += 1;
                }
                result => return result,
            }
        }
    }
}

#[derive(Debug, Clone, Copy)]
enum Circuit {
    Closed { failures: u32 },
    Open { until: Instant },
    HalfOpen { until: Instant },
}

pub struct Breaker {
    /// Tên service bên kia, dùng làm nhãn cho metric
    name: &'static str,
    state: Mutex<Circuit>,
    threshold: u32,
    cooldown: Duration,
}

impl Breaker {
    pub fn new(name: &'static str, threshold: u32, cooldown: Duration) -> Self {
        Self {
            name,
            state: Mutex::new(Circuit::Closed { failures: 0 }),
            threshold,
            cooldown,
        }
    }

    fn try_acquire(&self) -> bool {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        match *state {
            Circuit::Closed { .. } => true,
            Circuit::Open { until } | Circuit::HalfOpen { until } if Instant::now() < until => {
                false
            }
            Circuit::Open { .. } | Circuit::HalfOpen { .. } => {
                *state = Circuit::HalfOpen {
                    until: Instant::now() + self.cooldown,
                };
                true
            }
        }
    }

    fn record(&self, healthy: bool) {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        *state = match *state {
            _ if healthy => Circuit::Closed { failures: 0 },
            Circuit::Closed { failures } if failures + 1 < self.threshold => Circuit::Closed {
                failures: failures + 1,
            },
            _ => {
                tracing::error!(upstream = self.name, "cầu dao ngắt");
                Circuit::Open {
                    until: Instant::now() + self.cooldown,
                }
            }
        };
        let is_open = !matches!(*state, Circuit::Closed { .. });
        metrics::gauge!("circuit_breaker_open", "upstream" => self.name).set(if is_open {
            1.0
        } else {
            0.0
        });
    }

    pub async fn call<T, E>(
        &self,
        is_transient: impl Fn(&E) -> bool,
        op: impl Future<Output = Result<T, E>>,
    ) -> Result<T, CallError<E>> {
        if !self.try_acquire() {
            return Err(CallError::CircuitOpen);
        }
        let result = op.await;
        self.record(!matches!(&result, Err(e) if is_transient(e)));
        result.map_err(CallError::Failed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn retry_stops_as_soon_as_the_breaker_opens() {
        let breaker = Breaker::new("test", 2, Duration::from_secs(5));
        let retry = Retry {
            max_attempts: 5,
            base: Duration::from_millis(10),
            cap: Duration::from_millis(100),
        };
        let mut calls = 0;
        let result: Result<(), _> = retry
            .run(
                |_| true,
                || {
                    calls += 1;
                    breaker.call(|_| true, async { Err("hỏng") })
                },
            )
            .await;
        // Lần 1, 2 gọi thật và làm ngắt cầu dao. Lần 3 bị chặn, và không thử tiếp nữa.
        assert_eq!((result, calls), (Err(CallError::CircuitOpen), 3));

        sleep(Duration::from_secs(5)).await;
        let recovered = breaker.call(|_: &&str| true, async { Ok(1) }).await;
        assert_eq!(recovered, Ok(1));
        assert!(breaker.try_acquire() && breaker.try_acquire());
    }
}
