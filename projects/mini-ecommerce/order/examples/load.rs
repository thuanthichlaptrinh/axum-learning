//! Load test đi qua gateway, rồi ĐỐI CHIẾU SỔ SÁCH: chạy nhanh mà sai số hàng thì vô nghĩa.
//!
//!   cargo run --release -p shop-order --example load -- http://localhost:8090 2000 50
//!                                                       địa chỉ gateway        số đơn  số người mua cùng lúc
//!
//! Thử lại trong lúc payment bị lỗi 40%:
//!   PAYMENT_FAIL_PERCENT=40 docker compose --profile shop up -d payment

use std::time::{Duration, Instant};

use anyhow::{Context, ensure};
use futures_util::{StreamExt, stream};
use serde_json::{Value, json};
use uuid::Uuid;

#[derive(Clone)]
struct Shop {
    http: reqwest::Client,
    base: String,
    token: String,
}

struct Placed {
    http_status: u16,
    order: Value,
    took: Duration,
}

impl Shop {
    async fn open(base: String) -> anyhow::Result<Self> {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(20))
            .build()?;
        let email = format!("load-{}@example.com", Uuid::new_v4().simple());
        let account = json!({ "email": email, "password": "matkhau123" });
        let post = async |path: &str| -> anyhow::Result<Value> {
            let req = http.post(format!("{base}{path}")).json(&account);
            Ok(req.send().await?.error_for_status()?.json().await?)
        };
        post("/auth/register").await?;
        let login = post("/auth/login").await?;
        let token = login["access_token"]
            .as_str()
            .context("thiếu token")?
            .to_owned();
        Ok(Self { http, base, token })
    }

    async fn get(&self, path: &str) -> anyhow::Result<Value> {
        let req = self
            .http
            .get(format!("{}{path}", self.base))
            .bearer_auth(&self.token);
        Ok(req.send().await?.error_for_status()?.json().await?)
    }

    async fn stock(&self, product_id: i64) -> anyhow::Result<i64> {
        let products = self.get("/products").await?;
        products
            .as_array()
            .into_iter()
            .flatten()
            .find(|p| p["id"] == product_id)
            .and_then(|p| p["stock"].as_i64())
            .with_context(|| format!("không có sản phẩm {product_id}"))
    }

    async fn buy(&self, product_id: i64, card_token: &str) -> anyhow::Result<Placed> {
        let start = Instant::now();
        let res = self
            .http
            .post(format!("{}/orders", self.base))
            .bearer_auth(&self.token)
            .header("idempotency-key", Uuid::new_v4().to_string())
            .json(&json!({
                "items": [{ "product_id": product_id, "quantity": 1 }],
                "card_token": card_token,
            }))
            .send()
            .await?;
        Ok(Placed {
            http_status: res.status().as_u16(),
            order: res.json().await.unwrap_or(Value::Null),
            took: start.elapsed(),
        })
    }

    /// Đơn pending thì hỏi lại tới khi có kết quả. Trả về trạng thái cuối.
    async fn final_status(&self, order: &Value) -> anyhow::Result<String> {
        let id = order["id"].as_str().context("thiếu id")?;
        let mut status = order["status"].as_str().unwrap_or_default().to_owned();
        while status == "pending" {
            tokio::time::sleep(Duration::from_millis(500)).await;
            let order = self.get(&format!("/orders/{id}")).await?;
            status = order["status"].as_str().unwrap_or_default().to_owned();
        }
        Ok(status)
    }

    async fn buy_many(
        &self,
        product_id: i64,
        count: usize,
        concurrency: usize,
        decline_every: usize, // cứ bao nhiêu đơn thì một đơn dùng thẻ bị từ chối, 0 là không có
    ) -> anyhow::Result<Vec<Placed>> {
        stream::iter(0..count)
            .map(|i| async move {
                let declined = decline_every > 0 && i % decline_every == 0;
                let card = if declined { "tok_declined" } else { "tok_ok" };
                self.buy(product_id, card).await
            })
            .buffer_unordered(concurrency)
            .collect::<Vec<_>>()
            .await
            .into_iter()
            .collect()
    }
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let mut args = std::env::args().skip(1);
    let base = args.next().unwrap_or("http://localhost:8090".into());
    let count: usize = args.next().unwrap_or("2000".into()).parse()?;
    let concurrency: usize = args.next().unwrap_or("50".into()).parse()?;
    let shop = Shop::open(base).await?;

    println!(
        "1. {count} đơn, {concurrency} người mua cùng lúc, cứ 10 đơn thì 1 đơn bị từ chối thẻ"
    );
    let before = shop.stock(1).await?;
    let start = Instant::now();
    let placed = shop.buy_many(1, count, concurrency, 10).await?;
    let elapsed = start.elapsed();

    let mut took: Vec<_> = placed.iter().map(|p| p.took).collect();
    took.sort();
    let percentile = |p: usize| took[(took.len() - 1) * p / 100];
    println!(
        "   {:.0} đơn/giây, p50 {:.1?}, p95 {:.1?}, p99 {:.1?}",
        count as f64 / elapsed.as_secs_f64(),
        percentile(50),
        percentile(95),
        percentile(99),
    );
    let by_status = |s: u16| placed.iter().filter(|p| p.http_status == s).count();
    let (created, accepted) = (by_status(201), by_status(202));
    println!(
        "   {created} có kết quả ngay (201), {accepted} chờ thanh toán (202), {} lỗi",
        count - created - accepted
    );
    ensure!(created + accepted == count, "có đơn bị lỗi");

    let start = Instant::now();
    let (mut paid, mut cancelled) = (0, 0);
    for p in &placed {
        match shop.final_status(&p.order).await?.as_str() {
            "paid" => paid += 1,
            "cancelled" => cancelled += 1,
            other => anyhow::bail!("trạng thái lạ: {other}"),
        }
    }
    let sold = before - shop.stock(1).await?;
    println!(
        "   sau {:.1?}: {paid} đã trả tiền, {cancelled} bị huỷ, kho giảm {sold}",
        start.elapsed()
    );
    ensure!(
        sold == paid,
        "SAI SỔ: kho giảm {sold} nhưng có {paid} đơn đã trả tiền"
    );
    ensure!(
        cancelled == count.div_ceil(10) as i64,
        "số đơn huỷ không đúng"
    );

    let left = shop.stock(3).await?;
    println!("2. 200 người tranh nhau {left} vé cuối cùng");
    let placed = shop.buy_many(3, 200, 200, 0).await?;
    let mut paid = 0;
    for p in placed.iter().filter(|p| p.http_status < 300) {
        paid += i64::from(shop.final_status(&p.order).await? == "paid");
    }
    let refused = placed.iter().filter(|p| p.http_status == 409).count();
    let now_left = shop.stock(3).await?;
    println!("   {paid} người mua được, {refused} người nghe báo hết hàng, còn {now_left} vé");
    ensure!(
        paid == left.min(200) && now_left == left - paid,
        "SAI SỔ: bán sai số vé"
    );

    println!("Sổ sách khớp.");
    Ok(())
}
