//! Bài 17: Sống chung với service khác bị lỗi: timeout, retry, circuit breaker.
//! Xem docs/axum-docs/14-resilience.md
//!
//! Chạy:  cargo run -p lesson-17-resilience
//! Thử:
//!   curl -i localhost:3000/price/1                     (200)
//!   curl -i localhost:3000/price/99                    (404, không thử lại)
//!   curl -X POST localhost:3000/upstream/flaky         (bên kia cứ 3 lần thì lỗi 1)
//!   for i in $(seq 10); do curl -s -w ' [%{http_code}] %{time_total}s\n' localhost:3000/price/1; done
//!        → hầu hết vẫn 200 nhờ retry, chỉ chậm hơn một chút
//!   curl -X POST localhost:3000/upstream/slow          (bên kia treo)
//!   for i in $(seq 8); do curl -s -w ' [%{http_code}] %{time_total}s\n' localhost:3000/price/1; done
//!        → vài request đầu chờ timeout, sau đó cầu dao ngắt: trả 503 NGAY
//!   curl -X POST localhost:3000/upstream/ok            (chờ 5 giây, cầu dao tự đóng lại)
//! Test:  cargo test -p lesson-17-resilience

use std::{
    sync::{Arc, Mutex, PoisonError},
    time::Duration,
};

use axum::{
    Router,
    extract::{Path, State},
    http::StatusCode,
    routing::{get, post},
};
use tokio::time::{Instant, sleep, timeout};

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
enum CallError {
    #[error("bên kia đang lỗi")]
    Unavailable,
    #[error("bên kia không trả lời kịp")]
    Timeout,
    #[error("không có sản phẩm này")]
    NotFound,
    #[error("cầu dao đang ngắt, không gọi nữa")]
    CircuitOpen,
}

impl CallError {
    /// Chỉ thử lại lỗi TẠM THỜI. Thử lại NotFound một trăm lần vẫn là NotFound.
    fn is_transient(self) -> bool {
        matches!(self, Self::Unavailable | Self::Timeout)
    }
}

// ============================================================
// Phần 1: retry với exponential backoff và jitter
// ============================================================

struct Retry {
    max_attempts: u32,
    base: Duration,
    cap: Duration,
}

impl Retry {
    /// Chờ ngẫu nhiên trong [0, base * 2^lần], không vượt quá cap.
    /// Vì sao ngẫu nhiên (jitter)? 1000 client cùng lỗi một lúc mà cùng chờ đúng 100ms
    /// thì sẽ cùng quay lại một lúc, và đánh sập service vừa mới hồi phục.
    fn delay(&self, attempt: u32) -> Duration {
        let max = self.cap.min(self.base * 2u32.saturating_pow(attempt));
        max.mul_f64(fastrand::f64())
    }

    /// `op` là hàm TẠO ra future: mỗi lần thử cần một future mới, future cũ đã chạy xong rồi.
    ///
    /// CẢNH BÁO: chỉ retry thao tác "idempotent" (làm 2 lần giống hệt làm 1 lần).
    /// Timeout không có nghĩa là bên kia CHƯA làm. Retry "trừ tiền" có thể trừ hai lần.
    async fn run<T, F>(&self, mut op: impl FnMut() -> F) -> Result<T, CallError>
    where
        F: Future<Output = Result<T, CallError>>,
    {
        let mut attempt = 0;
        loop {
            match op().await {
                Err(e) if e.is_transient() && attempt + 1 < self.max_attempts => {
                    let delay = self.delay(attempt);
                    attempt += 1;
                    tracing::warn!(error = %e, attempt, ?delay, "thử lại");
                    sleep(delay).await;
                }
                result => return result,
            }
        }
    }
}

// ============================================================
// Phần 2: circuit breaker (cầu dao)
// ============================================================
//
//            lỗi liên tiếp >= threshold
//   Closed ─────────────────────────────► Open (trả lỗi ngay, không gọi)
//     ▲                                    │ chờ hết cooldown
//     │ thành công                         ▼
//     └────────────────────────────── HalfOpen (cho ĐÚNG MỘT request đi thử)
//                                          │ lỗi → quay lại Open

#[derive(Debug, Clone, Copy, PartialEq)]
enum Circuit {
    Closed {
        failures: u32,
    },
    Open {
        until: Instant,
    },
    /// Đang có người đi thử. Có hạn: lỡ request đó bị huỷ giữa chừng thì người khác được thử.
    HalfOpen {
        until: Instant,
    },
}

#[derive(Clone)]
struct Breaker {
    state: Arc<Mutex<Circuit>>,
    threshold: u32,
    cooldown: Duration,
}

impl Breaker {
    fn new(threshold: u32, cooldown: Duration) -> Self {
        Self {
            state: Arc::new(Mutex::new(Circuit::Closed { failures: 0 })),
            threshold,
            cooldown,
        }
    }

    /// Có được gọi không? Mutex thường là đủ: không có .await nào trong lúc giữ khoá.
    fn try_acquire(&self) -> Result<(), CallError> {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        match *state {
            Circuit::Closed { .. } => Ok(()),
            Circuit::Open { until } | Circuit::HalfOpen { until } if Instant::now() < until => {
                Err(CallError::CircuitOpen)
            }
            Circuit::Open { .. } | Circuit::HalfOpen { .. } => {
                *state = Circuit::HalfOpen {
                    until: Instant::now() + self.cooldown,
                };
                Ok(())
            }
        }
    }

    fn record(&self, healthy: bool) {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        *state = match (*state, healthy) {
            (Circuit::Closed { failures }, false) if failures + 1 < self.threshold => {
                Circuit::Closed {
                    failures: failures + 1,
                }
            }
            (_, false) => {
                tracing::error!("cầu dao NGẮT");
                Circuit::Open {
                    until: Instant::now() + self.cooldown,
                }
            }
            (_, true) => Circuit::Closed { failures: 0 },
        };
    }

    async fn call<T>(
        &self,
        op: impl Future<Output = Result<T, CallError>>,
    ) -> Result<T, CallError> {
        self.try_acquire()?;
        let result = op.await;
        // NotFound là câu trả lời hợp lệ: bên kia vẫn khoẻ
        self.record(!matches!(&result, Err(e) if e.is_transient()));
        result
    }
}

// ============================================================
// Phần 3: ghép lại. Thứ tự: retry( breaker( timeout( gọi ) ) )
// ============================================================

#[derive(Debug, Clone, Copy)]
enum Mode {
    Ok,
    Flaky,
    Slow,
}

/// Giả vờ là một service khác
async fn upstream(mode: Mode, product_id: u32) -> Result<u32, CallError> {
    sleep(Duration::from_millis(20)).await;
    if product_id == 99 {
        return Err(CallError::NotFound);
    }
    match mode {
        Mode::Flaky if fastrand::u8(0..3) == 0 => Err(CallError::Unavailable),
        Mode::Slow => {
            sleep(Duration::from_secs(60)).await;
            Ok(99_000)
        }
        Mode::Ok | Mode::Flaky => Ok(99_000),
    }
}

#[derive(Clone)]
struct AppState {
    mode: Arc<Mutex<Mode>>,
    breaker: Breaker,
}

impl AppState {
    fn mode(&self) -> Mode {
        *self.mode.lock().unwrap_or_else(PoisonError::into_inner)
    }

    async fn price(&self, product_id: u32) -> Result<u32, CallError> {
        let retry = Retry {
            max_attempts: 3,
            base: Duration::from_millis(100),
            cap: Duration::from_secs(1),
        };
        retry
            .run(|| {
                self.breaker.call(async {
                    // Timeout cho MỖI lần thử. Không có nó thì retry và breaker đều vô dụng:
                    // một lời gọi treo mãi không bao giờ thành "lỗi" để mà đếm.
                    timeout(
                        Duration::from_millis(500),
                        upstream(self.mode(), product_id),
                    )
                    .await
                    .unwrap_or(Err(CallError::Timeout))
                })
            })
            .await
    }
}

async fn price(
    State(state): State<AppState>,
    Path(product_id): Path<u32>,
) -> Result<String, (StatusCode, String)> {
    match state.price(product_id).await {
        Ok(price) => Ok(format!("{price} đ")),
        Err(e) => {
            let status = match e {
                CallError::NotFound => StatusCode::NOT_FOUND,
                CallError::Timeout => StatusCode::GATEWAY_TIMEOUT,
                CallError::Unavailable | CallError::CircuitOpen => StatusCode::SERVICE_UNAVAILABLE,
            };
            Err((status, e.to_string()))
        }
    }
}

async fn set_mode(State(state): State<AppState>, Path(mode): Path<String>) -> StatusCode {
    let mode = match mode.as_str() {
        "ok" => Mode::Ok,
        "flaky" => Mode::Flaky,
        "slow" => Mode::Slow,
        _ => return StatusCode::NOT_FOUND,
    };
    *state.mode.lock().unwrap_or_else(PoisonError::into_inner) = mode;
    StatusCode::NO_CONTENT
}

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt().with_env_filter("info").init();
    let app = Router::new()
        .route("/price/{product_id}", get(price))
        .route("/upstream/{mode}", post(set_mode))
        .with_state(AppState {
            mode: Arc::new(Mutex::new(Mode::Ok)),
            breaker: Breaker::new(5, Duration::from_secs(5)),
        });
    let listener = tokio::net::TcpListener::bind("0.0.0.0:3000").await.unwrap();
    tracing::info!("Đang chạy tại http://localhost:3000");
    axum::serve(listener, app).await.unwrap();
}

#[cfg(test)]
mod tests {
    use super::*;

    const RETRY: Retry = Retry {
        max_attempts: 3,
        base: Duration::from_millis(100),
        cap: Duration::from_secs(1),
    };

    #[tokio::test(start_paused = true)]
    async fn retries_until_success() {
        let mut calls = 0;
        let result = RETRY
            .run(|| {
                calls += 1;
                let result = if calls < 3 {
                    Err(CallError::Unavailable)
                } else {
                    Ok("xong")
                };
                async move { result }
            })
            .await;
        assert_eq!((result, calls), (Ok("xong"), 3));
    }

    #[tokio::test(start_paused = true)]
    async fn gives_up_and_never_retries_permanent_errors() {
        for (error, expected_calls) in [(CallError::Timeout, 3), (CallError::NotFound, 1)] {
            let mut calls = 0;
            let result: Result<(), _> = RETRY
                .run(|| {
                    calls += 1;
                    async move { Err(error) }
                })
                .await;
            assert_eq!((result, calls), (Err(error), expected_calls));
        }
    }

    #[test]
    fn delay_never_exceeds_the_cap() {
        for attempt in [0, 3, 10, 40] {
            assert!(RETRY.delay(attempt) <= RETRY.cap);
        }
    }

    #[tokio::test(start_paused = true)]
    async fn breaker_opens_then_recovers_through_one_trial() {
        let breaker = Breaker::new(2, Duration::from_secs(5));
        let fail = async || {
            breaker
                .call::<()>(async { Err(CallError::Unavailable) })
                .await
        };

        assert_eq!(fail().await, Err(CallError::Unavailable));
        assert_eq!(fail().await, Err(CallError::Unavailable)); // lần 2: ngắt
        assert_eq!(fail().await, Err(CallError::CircuitOpen));

        sleep(Duration::from_secs(5)).await;
        assert_eq!(breaker.try_acquire(), Ok(())); // một request được đi thử
        assert_eq!(breaker.try_acquire(), Err(CallError::CircuitOpen)); // những cái khác thì không
        breaker.record(true);
        assert_eq!(breaker.try_acquire(), Ok(()));
    }

    #[tokio::test(start_paused = true)]
    async fn slow_upstream_stops_being_called() {
        let state = AppState {
            mode: Arc::new(Mutex::new(Mode::Slow)),
            breaker: Breaker::new(3, Duration::from_secs(5)),
        };
        assert_eq!(state.price(1).await, Err(CallError::Timeout)); // 3 lần thử, cầu dao ngắt
        let start = Instant::now();
        assert_eq!(state.price(1).await, Err(CallError::CircuitOpen));
        assert_eq!(start.elapsed(), Duration::ZERO); // không chờ giây nào
    }
}

// BÀI TẬP:
// 1. Thêm "fallback": khi CircuitOpen, trả giá cũ đã lưu lần trước kèm header `x-stale: true`.
// 2. Thêm thời hạn TỔNG 1 giây cho cả 3 lần thử. Đặt timeout() ở đâu?
// 3. Đổi thứ tự thành breaker(retry(...)). Cầu dao ngắt sau bao nhiêu lần gọi thật? Cách nào hay hơn?
